# hio_bare

Cúl-phláta neamh-ábhartha agus unikernel do hio. Cuirtear comhbhuanach `BarePlatHook` a chuirtear ar fáil ag an gcód leibhéal an bhorda in áit glaoch córas oibriúcháin: uimheán aon-achomhair, fanacht ghearr `sevl`/`wfe`, codladh fada `wfi` agus hiontripseanna idir-núicil, ina theannta sin dá fhreothar críochnaithe do ghléasanna bloc agus do chairteanna líonra. Ceanglaítear eangáil tomaid, monacht chur ar an mbos, cuimhne roinnte, eangáil tasc, consól agus comharthaí le gléasanna réimse in-ionsáite, gan gá gach gléas a chur isteach san ábhar céanna.

Ní bhraitheann na dtiocair ach ar `core` agus `alloc`, agus is féidir iad a chompíláil go díreach ar `target_os = "none"`. Fannann seolta faoi smacht an tsnáithe imlithe: ghlacann an rithiú léirmhínitheoirí as an gcíuine seachadta agus prógálann sé an gléas; tar éis críochnú an ghléis, áirítear fáinne críochnaithe an iascaíona le `BareDoneItem`, agus ní dhéanann an t-iascaíon ach oibríochtaí ar thaobh an strainn gan aonrú ná gan sreang bhlochálach. Rítheann iascaíonna an réimse go sioncronach ar an núicléas ósta, is féidir sreang leibhéil an phlaigh a choinneáil go gearg, ach ní cheadaítear blocáil ná cadhadh.

## Príomhthréithe

- Dhá fháinne seachadta agus dhá fháinne críochnaithe: cuirtear iarratais ghléas bloc agus líonra i gciúine ar leith; glacann cód leibhéil an phlaigh léirmhínitheoirí de réir chiuine, agus áirítear críochnuithe ar thaobh an strainn de réir eochra an tslata.
- Táscair an tslata de réir iarratas: ní ghlacann an t-iascaíon slata ag tosú; méadaíonn an cumas de réir leathana ag an chéad scríobh suas go dtí uasteorainn `sq_cap`, agus fanann seoltaí na mslataí seasta tríd an ngnáthshreabhadh saolré an léirmhínitheora.
- Cosaint in aghaidh athúsáide: méadaítear an gheinealach nuair a scaoiltear slat; déanann críochnú máthar tar éis cealaigh an tascáin cailliúnt mar chríochnú sean de bharr mí-chomhoibre sa gheinealach, agus ní bhuaileann sé slat athúsáidte.
- Dúiseacht gan chaillteanas: déantar cód na dúiseachta agus an comhaireamh críochnaithe a chomhbhrú isteach in aon `AtomicU64` amháin, agus déantar an fógra a éileamh agus an ghlúin a chur chun cinn le haon CAS amháin; déantar bailíochtú sa chriticiúil chéanna roimh chodladh, úsáidtear `sevl`/`wfe` le haghaidh feithimh ghearr, agus `wfi` mar aon le hidirbhriseadh idir-lárnach le haghaidh feithimh fhada.
- Tréithe ingearacha: tá `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` ar leith acu féin; tá siad uile dúnta de bhun, agus is féidir iad a chomhdhathú go saor i gcompíláil ar `aarch64-unknown-none` agus `x86_64-unknown-none`。
- Deighlúin earnála in sábháil: a nascann `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` tríd `BareDriver::set_*_hook`; nuair a bhíonn deighliún in easnamh, fhilleann an gcumas comhréireach `Unsupported`, agus dhíchumasóidh `cap()` an gcumas sin freisin.
- Seiceáil óstánna na gcuí: iompraíonn cuí fiach greamhais agus fiach comharthaí aithintí ósta; nuair a chuirtear iad le tiocaire eile, filleann `InvalidInput`, gan oibríochtaí mí-chuí ar shlatanna gan baint.
- Gan spleochoireacht ar an leabharlann chaighdeánach: comhlíonadh lámhdhéanta `Display` do earráidí istigh sa tiomóir agus a aistrítear go `hio_trait::IoError`, a gcoinnítear cód stáid bhunaidh an ghléisi; gléasanna réimse a fheiceann `IoResult` go díreach, agus ní nochtar an eangáil earráid inteach ar an n-ábhair oscailte.

## Geataí Gné

| Ainm Gné   | Cumasaithe leo   | Cumais Nua                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Folamh réamhshocraithe   | Aon cheann   | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` agus `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Aon cheann   | `ShmDriver`, `BareShmRegion`, `BareShmHook` agus tairisigh ailínithe                    |
| `proc`   | Aon cheann   | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

Ní thugtar isteach `hio_slab` ach amháin i slisní a bhfuil tábla sliotán in-athshlánaithe de dhíth orthu; is trí chrúcaí fearainn amháin a dhéantar `shm` agus `proc` a láimhseáil go hiomlán, agus ní tharraingítear an spleáchas sin isteach.

## Eagrú comhaid

| Comhad                   | Ábhar                                                                |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Eangair mheidhe agus eangair oscailte.                               |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` agus `BareNullHook` in-aistriúil.     |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, scuaineanna tuairisceoirí agus tábla sliotán a fhásann de réir mar is gá. |
| `src/future.rs`          | Tascanna oibríochta atá ag feitheamh ar chríochnú: stád, toradh fada shéanta, buafán luidhe agus buafán scríobh. |
| `src/error.rs`           | Ceannt earráide inmheánacha agus dhíchódú stád críochnaithe.        |
| `src/event_queue.rs`     | Cíuine imeachtaí atá in úsáid choiteann ag greamháis, eangair agus consol. |
| `src/op.rs`              | Cóid oibríochtaí an léirmhínitheora, suíomh roghanna agus suíomh brataí críochnaithe. |
| `src/fs.rs`              | Tuarmscaoil `FsDriver` agus `BareFile`.                              |
| `src/fs_bulk.rs`         | Tuarmscaoil `FsBulkDirDriver`: eangair i mbaisc agus eolas toirte.  |
| `src/net.rs`             | Tuarmscaoil `NetDriver`, `BareSock`, `BareUnboundSock` agus `BareBufPool`. |
| `src/watch.rs`           | Tuarmscaoil `WatchDriver`, `BareDirWatch` agus cíuine imeachtaí eangair. |
| `src/mount.rs`           | Tuarmscaoil `MountWatchDriver`, `BareMountWatch` agus cíuine imeachtaí taisce teo. |
| `src/shm.rs`             | Tuarmscaoil `ShmDriver` agus `BareShmRegion`.                        |
| `src/proc.rs`            | Tuarmscaoil `ProcSpawnDriver` agus ag fiosrú stád scarthaithe.       |
| `src/tty.rs`             | Tuarmscaoil `TtyDriver`, `BareRawGuard` agus cíuine imeachtaí consol. |
| `src/signal.rs`          | Tuarmscaoil `SignalDriver`, `BareSignal` agus seoladh léarscáil bhita strainn. |
| `tests/bare_sim.rs`      | Simiúchán déanach: iontráil críochnaithe, straining idir-núicléis, am-imeartha agus cealaigh. |
| `tests/bare_ext_sim.rs`  | Simiúchán iascaíonna réimse: eangáil toirte, greamháis, leathanaí comhroinnte, tascanna, consol agus comharthaí. |

## Úsáid agus eangair

Déanann cód leibhéil an phlaigh an t-iascaíon ar dtúis, ansin seoltar an t-iascaíon chuig an tsnáithe imlithe:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Spine iascaíona an phlaigh: léann nó tiocraigh gach modh an crua-ábhar cuí.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Léigh an uaireadóir leibhéil an phlaigh
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Spreag sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Seiceáil ginealach tógála arís, ansin wfi nó hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Spreag straining idir-núicléis
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Iolraigh críochnuithe bloc atá in éileamh chuig out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Iolraigh críochnuithe líonra atá in éileamh chuig out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Ar dtúis, déanann an tsnáithe imlithe na léirmhínitheoirí staidseacha a shcríobh amach, prógálann an gléas leo, ansin fanann ar chríochnú nó ar thógáil thar-núicléis.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Prógáil an gléas bloc le item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

Glacann `BareDriver::with_shared_hook` le `Arc<dyn BarePlatHook>`; is féidir le cód leibhéil an phlaigh cuí an iascaíon chéanna a choimhead don iontráil strainn, agus leanann an tsnáithe imlithe `Rc<BareDriver>` ina leas.

### Tiocair

- `new` / `new_on`: cruthaíonn an t-iascaíon agus cuí tógála de réir `DriverCfg`; is nialas an próiseáil lóighiciúil ar bhonn.
- `with_shared_hook`: cruthaíonn an t-iascaíon le hiascaíon chomhroinnte, chun iontráil strainn a choimhead ar an taobh phlaigh.
- `now_ns`: léann clóig monatónach leibhéil an phlaigh, sásaíonn `Clock` ar an am céanna.
- `flush_submit`: iolraíonn léirmhínitheoirí staidseacha go dtí an gcíuine seachadta atá in-ionnasc; nuair atá `submit_all` bróga, iolraítear 32 ag an bhfilleadh ar a mhéad.
- `drain_blk_submit_li` / `drain_net_submit_li`: glacann léirmhínitheoirí de réir aicme an ghléis, filleann líon na n-einrithe.
- `submit_wait`: seoladh ar dtúis, ansin dréan faoinn dhá fháinne críochnaithe; nuair nach bhfuil críochnú ann, téann isteach i mfeamh gaird nó `wfi` de réir ama-imeartha; má thóghtar le straining idir-núicléis, filleann nialas.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: comhaireamh na sliotán ar siúl, na gcríochnuithe sean, na ndílleachtaí a scaoiltear le críochnú tar éis cealaithe, na dtuairisceoirí stáitse agus na dtuairisceoirí atá le tógáil.
- `local_wake`: filleann `BareWake` a léann an tsnáithe imlithe láimh.
- Déanann `BareQueue` idirdhealú idir scuaineanna aighneachta gléas bloc agus líonra; tuairiscíonn `slot_leak_cnt` na sliotáin nár tugadh ar ais fós nuair a scriostar an tiománaí, le haghaidh tástála bordleibhéil chun sceitheadh a fhíorú.

### Platóf agus toipeolaí

- Tuarmscaoil `BarePlatform<H>` `Platform`: filleann `probe_topo` `BareTopo` aon-núicléise, cruthaíonn `new_driver` an t-iascaíon le `H::default()`; úsáideann plaigh a dteastaíonn paraiméadtaí rithamaith `BareDriver::new_on` go díreach.
- Cruthaíonn `BareTopo::new` (agus `Default`) toipeolaíocht feidhmíochta aonlárnach homaigineach; glacann `with_cpu_li` le tábla próiseálaithe an bhoird féin; taifeadann `pin_current` an lárnach reatha, agus fíoraíonn `pin_verify` an taifead.
- Tuarmscaoil `BareWake` `RemoteWake`: méadaíonn `wake` ginealach tógála agus spreagann straining idir-núicléis; nuair is é an núicléas foinse an núicléas ósta féin, úsáideann `wake_from_core` `sev`.

### Córas comhaid

Nuair a chnithe `fs`, tuarmscaoiltear `FsDriver`, cinneadh aonair `BareFile`, agus `Cap::direct_io` fíor.

- Téann oscailt, lú, scríobh, comhchruinniú, cur fad, torthánú, comhairle rochtana agus dúnadh faoi gcíuine seachadta bloc; coimhdeann an t-iascaíon na buafáin agus na slábháin go dtí an críochnú.
- Cóipeálann `file_stat` agus `fs_stat` `FileStat` a scríobh an gléas ar ais as buafán toir an tslata; is 128 bhiyte fad shéanta é an buafán toraidh.
- Fillonn `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` agus `fs_sync_dir` stád amháin ar ais.
- Fillonn `fs_read_dir` `Unsupported`: iompraíonn taifid eangair ainmfhíle athfhada, ní féidir le comhráth chomhpháirte an ABI seasta é a shloinneadh, teastaíonn formáid taifid féin ón mplaigh.

### Eangáin

Nuair a chnithe `net`, tuarmscaoiltear `NetDriver`.

- Roinníonn `sock_open` uimhir soicéid agus seolann léirmhínitheoir rialaithe chuig an gcíuine seachadta líonra; feic suíomhanna an mheidhe `op`; aistríonn `sock_adopt` cuí gáin nasc go `BareSock` atá áirithe ag an imle.
- Fillonn `buf_pool_new` `BareBufPool`, taifeachann líon na mroinn agus líon na mbyte in aghaidh gach roinn; má tá líon na mroinn nó líon na mbyte in aghaidh gach roinn nialas, déanann sé dínit. Is `Vec<u8>` é `ManagedBuf`.
- Téann `sock_close` faoi fháinne críochnaithe líonra, agus deirtear an cuí arís tar éis críochnú.

### Fíoch

Nuair a chnithe `watch`, tuarmscaoiltear `WatchDriver`.

- Coimhdeann `dir_watch_open` an slábhá agus suíomhanna scagaithe, díníonn scagadh folamh; tar éh don mplaigh athrú eangair a ghlacadh ar an tsnáithe imlithe, gairtear `inject_dir_event`, lúibíonn an t-iascaíon an t-imeacht agus tógann an t-iascaíon aonair.
- Nuair a scriostar cuí an fhíocha, glustar a himeachtaí féin agus a dtaisceoirí; fiú mura ndúnann `dir_watch_close` go soiléir, ní fhanann imeacht ar bith.
- Glacann `dir_watch_next` gach imeacht den fhíoch sin i bhfilleadh amháin; nuair a chealaítear an t-iascaíon, glustar na taisceoirí amháin, ní fhanann imeacht ar bith.
- Is idimh-eangáil í `dir_watch_close`; dítear imeachtaí tar éis dúnadh, agus filleann `Closed` ar fheitheamh ina dhiaidh.
- Téann `proc_wait_exit` agus `raw_fd_wait` trí fháinne críochnaithe an líonra, agus díchódaíonn siad an stádas scoir agus an bhratach ullaimh faoi seach; is é `BareRawHandle` an láimhseáil éisteachta do thuairisceoirí amh. Má tá `proc` cumasaithe agus crúca suite ag an am céanna, fiafraíonn `proc_wait_exit` de `BareProcHook::wait_exit` ar dtús, agus nuair a thugann an crúca `Unsupported` ar ais, filltear ar fháinne na gcríochnuithe.

### Iascaíonna réimse

Stóráiltear crúcaí fearainn go léir i bhfoirm `&'static dyn` laistigh den tiománaí, agus suiteáiltear iad le `set_*_hook`. I gcás crúca nár suiteáladh, filleann an glao comhfhreagrach `Unsupported`, agus glanann `IoDriver::cap()` an ghiotán chomhfhreagrach; léiríonn an tairiseach `CAP` na gnéithe comhdhearcadh-am go fóill. Is cur i bhfeidhm iomlán folamh de chrúcaí an ardáin é `BareNullHook`, le húsáid le tástáil agus le húsáid ag tosú bordleibhéil nach bhfuil crua-earraí ceangailte acu go fóill.

- `BareBlkVolumeHook` (`fs`/`watch`): tacaíonn `read_dir_bulk` agus `volume_info` le `FsBulkDirDriver`; soláthraíonn `mount_list` snáip thosaigh don fhíoch greamhais. Cruthaíonn scath toirte in-léamh amháin leibhéil an phlaigh taifid eangair go díreach, gan dul trí léirmhínitheoir bloc.
- `MountWatchDriver` (`watch`): ar an gcéad oscailt, síolann `mount_watch_open` an snáip leis an iascaíon; úsáideann an phlaigh `inject_mount_event` chun taisce teo a thuarmscaoileáil, nuashonraíonn an t-iascaíon an snáip agus tógann an t-iascaíon aonair. Má sháraíonn cruinne aon fhíoch 8 imeachta, láimhsiúintear mar aon `Overflow`, ba cheart don ghlaoch `mount_list` a athléamh. Iompraíonn an cuí aithintí ósta; nuair a chuirtear le tiocaire eile, filltear `InvalidInput`.
- `BareShmHook` (`shm`): filleann `shm_alloc` bunseol mapála dírí agus láimhseáil fhisiceach ó chomhthiomsú leathanach fisiceach in áirithe; fíoraíonn an tiománaí an t-ailíniú agus an fad, agus tugtar an chuóta ar ais trí `shm_free` nuair a scriostar `BareShmRegion`. Is é 4 KiB an t-ailíniú réamhshocraithe (`BARE_SHM_ALIGN`), tacaíonn `shm_create_aligned` suas le 16 KiB (`BARE_SHM_ALIGN_MAX`); glacann `shm_from_raw` seilbh ar réigiún atá aistrithe cheana trí `shm_adopt`, agus filleann sé `Unsupported` de réir réamhshocraithe.
- `BareProcHook` (`proc`): fillonn `spawn` pid agus cuí píopaí sreábh chaighdeánacha, seolann `signal` `ProcSignal`, tuairiscíonn `wait_exit` `ProcExitStatus`; nochtann `proc_wait_status` ag fiosrú stád scarthaithe.
- `BareConsoleHook` (`tty`): filleann `info` `TtyInfo`, agus filleann `set_raw` an staid amh a bhí ann roimh an athrú; athshocraíonn `BareRawGuard` an staid sin go beacht nuair a scriostar é, agus is féidir é a neadú go sábháilte. Úsáideann an bord `inject_tty_event` chun brú ar eochair, eochair shosaithe nó athrú ar mhéid an fhuinneoig a thuairisciú, agus dúisíonn `tty_next_event` tascanna atá ag feitheamh; is é `BARE_TTY_EVENT_MAX` an uasteorainn d'aon teagmhas amháin, agus is iad `BareTtyEvent` / `BareTtyEventKind` na cineálacha teagmhais.
- `BareSignalHook` (`signal`): ní dhéanann an cláraitheoir strainn ach suíomhanna adamhaigh a chur ar an léarscáil bhita; dréanann `take_pending` ar an núicléas imlithe; lúibíonn an t-iascaíon gach comhartha ar an bhfíoch a d'éileoidh é agus tógann an t-iascaíon, agus comhcheanglaítear comharthaí athfheistithe. Soláthraíonn `inject_signal`/`inject_signal_set` don tsnáithe imlithe seoladh díreach. Seiceáiltear óstánna ar chuí an fhíocha freisin; filleann cuí seachtrach `InvalidInput`.

## An ABI an léirmhínitheora

Is léirmhínitheoir `#[repr(C)]` le 12 réimse é `BareSubmitItem` (le réims líonadh soiléir `_pad`); léann `slot_key` nialas gur oibríocht rialaithe amháin atá i gceist, gan críochnú a aisghabháil. Soláthraíonn an meidh `op` cóid oibríochta seasta:

- Oibríochtaí comhaid 1 go 16, oibríochtaí líonra 32 agus 33, oibríochtaí fiach 48 agus 49.
- Iolraíonn `flag` roghanna oscailte, leibhéal comhchruinnithe, comhairle rochtana nó treo réidhtheartha; is cuí chomhaid, soicéid, fiach nó próisis é `handle`; iolraíonn `off` agus `arg0`, `arg1` idirim agus scálaraí breise; soláthraíonn `addr` agus `len` ionchur, agus `out_addr` agus `out_len` aschur fada shéanta.

Is taifid `#[repr(C)]` 16 bhiyte é `BareDoneItem`: léann `slot_key` an slat, is líon byte, cuí nó stád diúltach é `res`, is brat réidhtheartha nó stád scarthaithe é `flag`. Mapáiltear stád diúltach go `IoError`, coimeádtar an cód bunaidh.

