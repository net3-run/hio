# hio_linux_sys

Sylfaen rhinnydd systemau penodol-Linux ar gyfer amrediad hio, a rannir gan gefn cwblhau `io_uring` a chefn barod `epoll`: archwilio topled, cloc monotonig, craidd TLS, gwehidi mas ar directorïau, deilliad broses, stôr gyffredinol enwau, peiriain signalau, ac golygu ffeiliau a brosesau seiliedig ar `inotify` a `pidfd`.

Mae mecanyddiau cwblhau'r ddau grefn Linux yn wahanol, ond mae'r galwadau system dan eu gwynt bron yn union yr un fath. Mae canoli'r rhinnyddion hyn mewn un lle, mae cefnau'n cadw cylchoedd digwyddiad a chydlyniadau cymeriadau yn unig, ac mae gwahaniaethau craidd yn cael eu mynegi drwy `cfg` a gataidd nodweddion.

## Nodweddion craidd

- Caiff topled ei darllen i'r unwaith: nid yw `probe_cpu_li` ond yn darllen gorchuddau hybyddraeth a phriodweddau sysfs a adroddir gan y craidd; mae cyfyngiadau cpuset gwrthrychau a `taskset` yn gweithredu'n naturiol; caiff cernyn mawr/llai, nodedd NUMA a grwpiau cernyn un SMT eu dadansoddi gyda' i gyd, ac mae `LinuxTopo` a `LinuxClock` yn gweithredu `Topology` a `Clock` yn uniongyrchol.
- Caiff pinio CPU a chloc eu gwahanu: mae `pin_current` yn gosod gorchudd hybyddraeth a pholis stôr, mae `confine_current` yn cyfyngu thred i grŵp o GPs a'n cadw hyblygrwydd sefydlu, mae `pin_verify` yn ail-archwilio a yw'r thred cyfredol wedi'i binio at GB targed yn unig, ac mae `mono_now_ns` yn darllen nanomodrion `CLOCK_MONOTONIC`.
- Mae craidd TLS yn adlewyrchu ABI craidd fel y mae: mae `TlsCryptoInfo` a strwythurau allwedd cofnodion tair math wedi'u trefnu byth ar byth yn dilyn `linux/tls.h`, mae maint, aliniad a phosdyddiad yn cael eu dilysu gan ddadwelediadau cyfnod cofrestro, ac mae bythau allweddau yn cael eu glanhau trwy ysgrifennu newidiol ar ddadlifo. Mae `probe_kernel_tls` yn cadw canlyniad archwilio unwaith mewn broses; ar lwyddiant gosod allwedd, ceisiir agor `TLS_TX_ZEROCOPY_RO` (5.19+) a `TLS_RX_EXPECT_NO_PAD` (6.0+) hyd eithaf, nid yw gwrthod gan greadur hen yn effeithio ar y gosodiad.
- Peiriain signalau lefel broses: nid yw prorydd `sigaction` ond yn cynyddu cyfrif cenhedlaeth heb law ac yn ysgrifennu i ddisgrifion gofrydd wedi'u cofrestro; mae `LinuxSignalState` yn lathro cyflwyno i bitau ar y gweithio yn ôl cenhedlaeth, ac mae gosod `0 -> 1` a chynullu `1 -> 0` yn rhannu gweithrediad broses unigol.
- Gwehidi directorïau un daith: mae `read_dir_bulk` yn cylchdroi `getdents64` ar un disgrifion directorïau, mae pob nodiant yn cwblhau metadat trwy `statx` ar yr un disgrifion, tynnu'n ôl i `fstatat` ar greadur hen; mae `volume_info` yn penderfynu gofod a phlygu caplusrwydd drwy `statfs` a `FS_IOC_GETFLAGS`.
- Deilliad broses heb wrthdaro: caiff chwilio llwybr, cyfuno amgylchyn, codi paramedrau, dilysu disgrifion etifeddwch a rhwydro llifon safonol eu cwblhau cyn `fork`; nid yw broses fer ond yn defnyddio galwadau system ddiogel signalau anghydlynol, ac mae methiant `execve` yn cael ei ddychwelyd trwy bibell gwall close-on-exec ac yn casglu'r broses fer.
- Stôr gyffredinol enwau wedi'i siglau: mae `shm_create` yn dosbarthu drwy `memfd_create` ac yn siglau gyda `F_SEAL_SHRINK`, osgoi gwrthdaro enw `/dev/shm` a thueddiad difrod; mae `shm_from_raw` yn archwilio dilysrwydd disgrifion cyn cymeryd eiddo.
- Golygu disgrifion unigol: nid yw `LinuxDirWatch` ond yn dal un disgrifion `inotify` anghloi ac un dynodiad golygu craidd, mae enwau digwyddiadau yn cael eu dadansoddi ar bythau craidd; mae `open_pidfd` a `reap_pidfd` yn aros am brosesau fer i adael drwy `pidfd`, tynnu'n ôl i `waitpid` ar greadur hen.

## Gataidd nodweddion

| Enw nodwedd    | A agor ynghyd         | Gallu newydd                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Nodwedd wag wrth reol | Dim              | `LinuxSysError`, modul `topo` (topled, pinio CPU, cloc monotonig)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Dim               | Nodwedd wag; mae `SOL_TLS`, `TCP_ULP`, cysonion `TLS_*`, strwythurau allwedd cofnodion a `install_ktls_key` bob amser yn cael eu cofresgu ar Linux |
| `proc`    | Dim               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Dim               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` ac ail-allbwnio `POSIX_SUPPORTED`                                |
| `watch`   | Dim               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ar nodedd nad yw'n Linux, nid yw ond modul gwall a `LinuxSysError` yn cael eu cofresgu; caiff pob modul arall ei ddiwertho gan `cfg`, ac mae'r crate hyd yn hyn yn gallu adeiladu'n gywir, sy'n gwneud gwertho trancheu'r gwaithle cyfan yn haws.

## Drefn ffeiliau

- `src/lib.rs`: trefn modïau a gataidd nodweddion.
- `src/error.rs`: `LinuxSysError` a throsi i `IoError`.
- `src/topo.rs`: gorchuddau hybyddraeth, dadansoddi cernyn mawr/llai sysfs a NUMA, pinio CPU, `parse_cpu_list`, CPU cyfredol, `LinuxTopo`, `LinuxClock` a `mono_now_ns`.
- `src/eventfd.rs`: creu a gollwng cyfrifwyr gofrydd a rannir gan y ddau grefn Linux.
- `src/volume.rs`: geometreg bloc cyfwng ac archwilio plygu caplusrwydd, i'w rhannu gan wehidi mas directorïau a lluniau gosod.
- `src/ktls.rs`: cysonion craidd TLS, strwythurau allwedd cofnodion, `probe_kernel_tls` a `install_ktls_key` (yn cael eu cofresgu bob amser ar Linux, mae nodwedd `ktls` yn aros yn wag i gynnal orthogonaledd y graff dibyniaeth).
- `src/signal.rs`: prorydd `sigaction`, sleo disgrifion gofrydd, cyfrifiadur lefel broses a llawysgriftau signalau (nodwedd `signal`).
- `src/fs_bulk.rs`: gwehidi mas `getdents64` a metadat `statx` (nodwedd `fs`).
- `src/proc.rs`: deilliad heb wrthdaro `fork`/`execve`, rhestr wen disgrifion a chynullu signalau (nodwedd `proc`).
- `src/shm.rs`: dosbarthu, mewnforio a mapio stôr gyffredinol siglawd `memfd` (nodwedd `shm`).
- `src/watch.rs`: monitro cyfeiriadur `inotify`, aros am derfyniad proses `pidfd` a masg polio disgrifydd crai (nodwedd `watch`); mae `drive_dir_watch`, `wait_proc_exit` a `wait_raw_fd` yn crynhoi'r gwahaniaethau olaf sydd ar ôl yn y llif aros rhwng y ddau gefn Linux.
- `src/mount.rs`: llun `/proc/self/mountinfo`, gwahaniaeth trefnedig a golygu gosod (nodwedd `watch`).

## Defnydd a rhyngwyneb

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Nid yw ond yn dychwelyd cernynau logicol a ganiatir gan gorchudd hybyddraeth y craidd; mae cpuset gwrthrychau a taskset yn gweithredu'n naturiol.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bino'r thred cyfredol, ac ail-darllen i ddilysu.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Cloc nanomodrion monotonig, tarddiad unrhyw, dim ond i'w chymharu ag arddangosion yr un cloc.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topled a chloc

Mae `probe_cpu_li` yn dychwelyd cernynau logicol a ganiatir; mae `LinuxTopo` a `LinuxClock` yn gweithredu `Topology` a `Clock` yn unigol. Mae `pin_current` yn binio thred, mae `confine_current` yn cyfyngu thred i grŵp o geryn a'n cadw hyblygrwydd sefydlu, mae `pin_verify` yn ail-darllen i ddilysu.

### Craidd TLS

Mae `TlsCryptoInfo` a allweddau cofnodion anfon/dderbyn wedi'u trefnu yn dilyn `linux/tls.h`, mae `probe_kernel_tls` yn cadw canlyniad archwilio unwaith, mae `install_ktls_key` yn gosod allwedd ar sôcsét.

### Golygu directorïau a brosesau

Mae `LinuxDirWatch::open` yn creu golygu `inotify`, mae `drain_event_li` yn dadansoddi digwyddiadau ar bythau craidd; mae `open_pidfd` a `reap_pidfd` yn aros am brosesau fer i adael, tynnu'n ôl i `waitpid` ar greadur hen.

### Stôr gyffredinol

Mae `shm_create` yn dosbarthu drwy `memfd_create` ac yn siglau gyda `F_SEAL_SHRINK`, mae `shm_from_raw` yn dilysu dilysrwydd disgrifion cyn cymeryd eu gweithrediad.
