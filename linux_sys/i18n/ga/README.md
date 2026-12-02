# hio_linux_sys

Bonn phrionsabal córais speisialta Linux do an runtime hio, á roinn choiteann ag cúil `io_uring` críochnaitheach agus cúil `epoll` ábhairtheach: scrúdú toipeolaíochta, clog aonairse, TLS néacleáin, sganáil mhaisch chomhadlann, díorthú próiseas, cuimhne roinnte anonna, innlín chomhartha, agus breathnú ar chomhaid agus ar phróisis bunaithe ar `inotify` agus ar `pidfd`.

Tá meicníochtaí críochnaithe éagsúla ag an dá chúil Linux, ach tá gairí córais faoi bhun sin beagnach comhionann. Ag lón na bprionsabal seo in áit amháin, ní mór a choinneáil ag an gcúil ach fáinne tachairt agus ceangal conarbh; is féidir difríochtaí néacleáin a chur in iúl le `cfg` agus le geataí gnaí.

## Príomghnéithe

- Toipeolaíocht: léamh aon uair — ní líníonn `probe_cpu_li` ach an mhásc ghaolmhaireachta a shocraíonn an néacleán agus airíonna sysfs; tá srianta cpuset an ghoirtéire agus `taskset` éifeachtach go nádúrtha; parsáiltear cearc mhóra agus beaga, nódanna NUMA agus grúpaí SMT ar fad; cuimeann `LinuxTopo` agus `LinuxClock` `Topology` agus `Clock` go díreach.
- Ceangal croí agus clog scartha: socraíonn `pin_current` an mhásc ghaolmhaireachta agus polas cuimhne; srianann `confine_current` an tsnáithe le grúpa CPU agus coimeáid sileasúl an scéimh; deimhníonn `pin_verify` arís an bhfuil an tsnáithe reatha ceangailte don CPU sprioc amháin; léann `mono_now_ns` nánais ó `CLOCK_MONOTONIC`.
- TLS néacleáin: mapáil ABI néacleáin mar atá — leanann `TlsCryptoInfo` agus trí struchtúr eochair taifhde an socrú bith ar bith de `linux/tls.h`; deimhneann aiscrteanna ama comhadaithe méid, ailíniú agus aiseachtaí; nialaítear bithí eochair le scríobh imbhuanaitheach ag an díchoinneamh. Tacaíonn `probe_kernel_tls` toradh scrúdaithe amháin laistigh den phróiseas; tar éis eochair a bhunú go rath, déantar iarracht `TLS_TX_ZEROCOPY_RO`（5.19+）agus `TLS_RX_EXPECT_NO_PAD`（6.0+）a chumasú; níl diúltú néacleán níos sine buailteach leis an mbunú.
- Innlín chomhartha ar leibhéal an phróiseas: ní dhéanann láimhneoir `sigaction` ach cuntas gineartha gan sioncán a mhéadú agus é a scríobh i léarscáilín cuimhnithe cláraithe; lachann `LinuxSignalState` seachadadh go bithí feichte de réir ghineartha; roinneann bunú `0 -> 1` agus athchóras `1 -> 0` díreach phróiseas amháin.
- Sganáil aonchuairt chomhadlann: cearnaigh `read_dir_bulk` `getdents64` ar léarscáilín comhadlann amháin, láimhsiú meiteashonraí gach iontráil trí `statx` ar an léarscáilín céanna; tairiseann néacleán níos sine go `fstatat`; cinneann `volume_info` spás agus fáladh uachtar/íochtar le `statfs` agus `FS_IOC_GETFLAGS`.
- Díorthú próiseas gan comhthuairc: déantar lorg slí, meascadh comhchionais, codú airm, deimhniú léarscáilíní oidhreacha agus snáithiú sruthanna caighdeánacha go léir roimh `fork`; úsáideann an gcléach gairí córais shábháilte comhartha asiontrónaí níos mó; filleann teip `execve` ar píopa earráide dúnta-ar-níbhéartú agus bailítear an gcléach.
- Cuimhne roinnte anonna shíolta: aicseann `shm_create` le `memfd_create` agus síollann le `F_SEAL_SHRINK`, ag seachaint coinbhlicthe ainmneacha `/dev/shm` agus fágáil crolachta; scrúdaíonn `shm_from_raw` bailíocht an léarscáilín sula nglacfar an óstáras.
- Breathnú aonléarscáilín: ní mholann `LinuxDirWatch` ach léarscáilín `inotify` amháin nach mblocálaigh agus aithint breathnaithe néacleáin amháin; parsáiltear ainmneacha tachairt de réir bithí amh; fanann `open_pidfd` agus `reap_pidfd` do shocrú amach an ghléich le `pidfd`; tairiseann néacleán níos sine go `waitpid`.

## Geataí gnaí

| Ainm gnaí    | Gnóthaí comhluaithe         | Cumas nua                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Gné folach réamhshocraithe | Dheim              | `LinuxSysError`, módúil `topo`（toipeolaíocht, ceangal croí, clog aonairse）                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Dheim               | Gné folach; tairisigh `SOL_TLS`, `TCP_ULP`, `TLS_*`, struchtúir eochair taifhde agus `install_ktls_key` cur i gcód go brách ar Linux |
| `proc`    | Dheim               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Dheim               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` agus `POSIX_SUPPORTED` athasláite                                |
| `watch`   | Dheim               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ar spriocphointí neamh-Linux, comhdaítear an mód earráide agus `LinuxSysError` amháin; meascaíonn `cfg` gach mód eile; áthógann an crate go gceart fós, oiriúnach do sheiceadh slise ar an spás oibre ar fad.

## Leagan comhaid

- `src/lib.rs`: eagraíocht na módúil agus geataí gnaí.
- `src/error.rs`: `LinuxSysError` agus aistriú go `IoError`.
- `src/topo.rs`: máisc ghaolmhaireachta, parsáil cearc mhóra/beaga agus NUMA in sysfs, ceangal croí, `parse_cpu_list`, CPU reatha, `LinuxTopo`, `LinuxClock` agus `mono_now_ns`.
- `src/eventfd.rs`: cruthú agus dréanadh cuntas cuimhnithe a roinntear idir an dá chúil Linux.
- `src/volume.rs`: gaeiméadracht bloic toirte agus scrúdú fálaithe uachtar/íochtar, a roinntear idir sganáil mhaisch chomhadlann agus scannán cónaithe.
- `src/ktls.rs`: tairisigh TLS néacleáin, struchtúir eochair taifhde, `probe_kernel_tls` agus `install_ktls_key`（comhdaítear i gcónaí ar Linux; coinnítear gné `ktls` folach chun ortagóneacht an ghrafa dhílis a choimeád）.
- `src/signal.rs`: láimhneoir `sigaction`, slocaí léarscáilín cuimhnithe, áireamhán leibhéal an phróiseas agus láithne chomhartha（gné `signal`）.
- `src/fs_bulk.rs`: sganáil mhaisch `getdents64` agus meiteashonraí `statx`（gné `fs`）.
- `src/proc.rs`: díorthú `fork`/`execve` gan comhthuairc, liosta bháin léarscáilíní agus seachadadh comhartha（gné `proc`）.
- `src/shm.rs`: aicseáil, allmhaíocht agus mapáil chomhchúis roinnte shiolta `memfd`（gné `shm`）.
- `src/watch.rs`: monatóireacht ar eolaire le `inotify`, fanacht le scor próisis trí `pidfd` agus masc vótaíochta tuairisceora amh (gné `watch`); cruinníonn `drive_dir_watch`, `wait_proc_exit` agus `wait_raw_fd` na difríochtaí atá fágtha sa sreabhadh feithimh idir an dá chúlaobh Linux.
- `src/mount.rs`: scannán `/proc/self/mountinfo`, difríocht shórtaithe agus breathnú cónaithe（gné `watch`）.

## Úsáid agus comhéagán

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Ní fhillíonn ach cearcalla loighciúla a cheadaíonn másc ghaolmhaireachta an néacleáin; tá srianta cpuset an ghoirtéire agus taskset éifeachtach go nádúrtha.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Ceanglaigh an tsnáithe reatha, agus déan léamh ar ais chun deimhniú.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Clog nánais aonairse; bunphointe ar bith; is féidir comparáid a dhéanamh le léamhanna ón gclog céanna amháin.
  let _now = mono_now_ns();
  Ok(())
}
```

### Toipeolaíocht agus clog

Fillíonn `probe_cpu_li` cearcalla loighciúla ceadaithe; cuimeann `LinuxTopo` agus `LinuxClock` `Topology` agus `Clock` de réir a chéile. Ceanglaíonn `pin_current` an tsnáithe; srianann `confine_current` an tsnáithe le grúpa cearc agus coimeáid sileasúl an scéimh; deimhníonn `pin_verify` trí léamh ar ais.

### TLS néacleáin

Leanann `TlsCryptoInfo` agus eochairí taifhde TX/RX an socrú i `linux/tls.h`; tacaíonn `probe_kernel_tls` toradh scrúdaithe amháin; cuireann `install_ktls_key` eochair i socad.

### Breathnú comhadlann agus próisis

Cruthaíonn `LinuxDirWatch::open` breathnú `inotify`; parsáiltear tachairtí ag `drain_event_li` de réir bithí amh; fanann `open_pidfd` agus `reap_pidfd` do shocrú amach an ghléich; tairiseann néacleán níos sine go `waitpid`.

### Cuimhne roinnte

Aicseann `shm_create` le `memfd_create` agus síollann le `F_SEAL_SHRINK`; deimhníonn `shm_from_raw` bailíocht an léarscáilín roimh óstáras a ghabháil.
