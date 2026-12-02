# hio_linux_sys

Bunn nan srùidean siostam sònraichte do Linux ann an ùine-rith hio, air a roinn eadar cùl-bhùth crìochnachaidh `io_uring` is cùl-bhùth deiseil `epoll`: sgrùdadh toipeolachais, uaireadan aon-sheòla, TLS niucailich, sganadh sgioba dhàireachd, ginealach pròiseise, cuimhne cho-roinna neo-airmnaichte, einnsean comharra, is sealladh air faidhnean is pròiseisean stèidhte air `inotify` is `pidfd`.

Tha crìochnachaidhean nan dà chùl-bhùth Linux eadar-dhealaichte, ach tha na gairmean siostam fo-làmh cha mhòr co-ionann. Air na srùidean a chruinneachadh ann an aon àite, chan eil cùl-bhùth a' cumail ach cearcall-tachairt is ceangal-chonradh; tha eadar-dhealachaidhean niucail air an abairt tro `cfg` is càil-feart.

## Prìomh fheartan

- Tha toipeolachas air a lughdachadh aon uair: tha `probe_cpu_li` a' leughadh a-mhàin na masg-chlìoimh aithghearr is feartan sysfs a tha an niucail a' deabhadh; tha cpuset an soith is crìoch `taskset` a' bith ann gu nàdarra; tha meacanaig meadh-mòr, nodan NUMA is aonadan SMT co-ionann air an lughdachadh, agus tha `LinuxTopo` is `LinuxClock` a' cur `Topology` is `Clock` an gnìomh gu dìreach.
- Tha ceangal niucail is uaireadan air an sgaradh: tha `pin_current` a' socair na masg-chlìoimh is poileataig chuimhne, tha `confine_current` a' cur crìoch air snàithlean ann an aonad CPU a-mhàin le gus-lìog gairm-machaire a' cumail, tha `pin_verify` a' dearbhadh a bheil an snàithlean làithreach ceangailte ris an CPU targaid a-mhàin, is tha `mono_now_ns` a' leughadh naigheimh-earannan `CLOCK_MONOTONIC`.
- Tha TLS niucailich air a mhìneachadh gu dìreach mar ABI niucail: tha `TlsCryptoInfo` is na structaran earrain-roinnead aig aon riaghailt air an rèiteachadh deireadh-bhaidhe gu deireadh-bhaidhe a-rèir `linux/tls.h`, tha meud, cothromachadh is àiteachan air an dearbhadh le dearbhadhan ùine-chumhachd, agus tha baidhean eanchaid air an glanadh le sgrìobhadh volatile nuair a thèid an sgrìobhadh a-mach. Tha `probe_kernel_tls` a' cumail toraidh aon sgrùdaidh ann an cùl-taic aghaidh-phròiseise; nuair a dh'fhaodas eanchaid a chuir a-steach, thèid `TLS_TX_ZEROCOPY_RO` (5.19+) is `TLS_RX_EXPECT_NO_PAD` (6.0+) a chur an gnìomh cho math 's a ghabhar, ach chan eil cùil niucail a' cur casg air a' chuir a-steach.
- Einnsean comharrain aig ìre phròiseise: chan eil làmh-ann `sigaction` ach àireamhaiche gun luath a' cur ris is a' sgrìobhadh don fhiosaire bhrùthadh a chaidh a chlàradh; tha `LinuxSignalState` a' cumail lìonaidh tro ghlacaidh don t-suimean-pàirteach, is tha `0 -> 1` a chuir a-steach is `1 -> 0` a tharraing air ais a' roinn aon làimhseachadh pròiseise.
- Sganadh aon-thuras air dàireachd: tha `read_dir_bulk` a' cearcall `getdents64` air aon fhiosair dàireachd, gach earrach a' cur a-steach meata-dhata le `statx` air an aon fhiosair, le niucail aosta a' tuiteam air ais gu `fstatat`; tha `volume_info` air a dhearbhadh le `statfs` is `FS_IOC_GETFLAGS` airson spàs is lughdachadh litrichean mòra-beaga.
- Ginealach pròiseise gun aoidion: tha lorg slat, meòrachadh àrainneachd, codadh parameters, dearbhadh fiosairean oisglach is ceangal sruthan stannardach uile deiseil mus tèid `fork`; chan eil am pròiseas a-mhàin a' gabhail gairmean siostam a tha sàbhail gu comharran neo-eisimeileach, agus nuair a theas `execve` thèid earr air feadh phìob earraidh close-on-exec a chur air ais agus an pròiseas a-mhàin air a thomhas.
- Cuimhne cho-roinna neo-airmnaichte le siubhlachd: tha `shm_create` a' sgrìobhadh le `memfd_create` is a' siubhlachadh le `F_SEAL_SHRINK`, a' seachnadh dùbhlachd ainm `/dev/shm` is fàilligeadh; tha `shm_from_raw` a' dearbhadh dligheachd fiosair mus tèid seilbh a ghabhail.
- Sealladh aon-fhiosaire: chan eil `LinuxDirWatch` ach aon fhiosair `inotify` gun bhadhca is aon aithne seallaidh niucail a' cumail, tha ainmean tachairt air an lughdachadh mar bhai-th-ùir; tha `open_pidfd` is `reap_pidfd` a' feitheamh air pròiseisean a-mhàin a' falbh, le niucail aosta a' tuiteam air ais gu `waitpid`.

## Càil-feart

| Ainm feart | A' cur an gnìomh cuideachd | Comas ùr |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Feart aotrom àbhaisteach | Gun rud | `LinuxSysError`, modull `topo` (toipeolachas, ceangal niucail, uaireadan aon-sheòla) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Gun rud | Feart aotrom; tha `SOL_TLS`, `TCP_ULP`, cunbhalach `TLS_*`, structaran earrain-roinnead is `install_ktls_key` air an togail aig an àm air Linux |
| `proc` | Gun rud | `proc_spawn`, `proc_kill` |
| `shm` | Gun rud | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` is `POSIX_SUPPORTED` air an ath-ruigs |
| `watch` | Gun rud | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Airson targaid nach eil Linux, chan eil ach modull earraidh is `LinuxSysError` air an togail; tha gach modull eile air a chur a-mach le `cfg`, agus faodas an crate a thogail gu h-àbhaisteach, a' dèanamh sgrùdadh tanaichean air a' ghnìomh-raon iomlan furasta.

## Sgrìobhadh faidhnean

- `src/lib.rs`: òrgainn mhodullan is càil-feart.
- `src/error.rs`: `LinuxSysError` is tionndadh gu `IoError`.
- `src/topo.rs`: masg-chlìoimh, lughdachadh meadh-mòr is NUMA sysfs, ceangal niucail, `parse_cpu_list`, CPU làithreach, `LinuxTopo`, `LinuxClock` is `mono_now_ns`.
- `src/eventfd.rs`: cruthachadh is falamhachadh àireamhaiche bhrùthadh co-roinnte eadar an dà chùl-bhùth Linux.
- `src/volume.rs`: gèomataireachd blocan làimhe is lughdachadh litrichean mòra-beaga, co-roinnte eadar sganadh sgioba dhàireachd is sgrìn-mhaidheant.
- `src/ktls.rs`: cunbhalach TLS niucailich, structaran earrain-roinnead, `probe_kernel_tls` is `install_ktls_key` (air an togail aig an àm air Linux, tha an feart `ktls` a' cumail falamh gus an graf eisimeileachd a chumal neodrach).
- `src/signal.rs`: làmh-ann `sigaction`, slat fhiosaire bhrùthadh, clàraiche pròiseise is làmh-riaghlaidh comharran (feart `signal`).
- `src/fs_bulk.rs`: sganadh sgioba `getdents64` is meata-dhata `statx` (feart `fs`).
- `src/proc.rs`: ginealach `fork`/`execve` gun aoidion, liosta-geal fiosairean is lìonadh comharran (feart `proc`).
- `src/shm.rs`: sgrìobhadh, tòimhseachadh is maip fhaighinn air cuimhne cho-roinna siubhlach `memfd` (feart `shm`).
- `src/watch.rs`: sùil air pasgan `inotify`, feitheamh air fàgail pròiseas `pidfd` agus masg ceisteachaidh tuairisgeul amh (feart `watch`); cruinnichidh `drive_dir_watch`, `wait_proc_exit` agus `wait_raw_fd` na h-eadar-dhealachaidhean a tha air fhàgail ann an sruth fettheamh an dà backend Linux.
- `src/mount.rs`: sgrìn-mhaidheant `/proc/self/mountinfo`, diofar òrdhach is sealladh maidhneant (feart `watch`).

## Cleachdadh is eagrachadh

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // A' toirt a-mach a-mhàin na niucean loidsgeach a bheir a masg-chlìoimh aithghearr a-steach; tha cpuset an soith is crìoch `taskset` a' bith ann gu nàdarra.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // A' ceangal an t-snàithlean làithreach, agus a' dearbhadh a-rithist.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Uaireadan aon-sheòla ann an naigheimh-earannan, tùs saor, chan urrainnear ach a choimeasadh le leughaidhean den aon uaireadan.
  let _now = mono_now_ns();
  Ok(())
}
```

### Toipeolachas is uaireadan

Tha `probe_cpu_li` a' toirt a-mach na niucean loidsgeach ceadaichte; tha `LinuxTopo` is `LinuxClock` a' cur `Topology` is `Clock` an gnìomh fa leth. Tha `pin_current` a' ceangal snàithlean, tha `confine_current` a' cur crìoch air snàithlean ann an aonad niucean le gus-lìog gairm-machaire a' cumail, is tha `pin_verify` a' dearbhadh a-rithist.

### TLS niucailich

Tha `TlsCryptoInfo` is eanchaid earrain-roinnead aig aon riaghailt a-rèir `linux/tls.h`, tha `probe_kernel_tls` a' cumail toraidh aon sgrùdaidh, is tha `install_ktls_key` a' cur eanchaid a-steach air siobas.

### Sealladh dàireachd is pròiseisean

Tha `LinuxDirWatch::open` a' cruthachadh sealladh `inotify`, tha `drain_event_li` a' lughdachadh tachairtean mar bhai-th-ùir; tha `open_pidfd` is `reap_pidfd` a' feitheamh air pròiseisean a-mhàin a' falbh, le niucail aosta a' tuiteam air ais gu `waitpid`.

### Cuimhne cho-roinna

Tha `shm_create` a' sgrìobhadh le `memfd_create` is a' siubhlachadh le `F_SEAL_SHRINK`, is tha `shm_from_raw` a' dearbhadh dligheachd fiosair mus tèid seilbh a ghabhail.
