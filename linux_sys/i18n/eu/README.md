# hio_linux_sys

hio exekutze-denborako Linux-en sistemako primitiba oinarria, `io_uring` osaketa-osoko atzealdea eta `epoll` presteko atzealdea elkarrekin erabiltzen dutena: topologia detekzioa, erloju monotonoa, nukleoko TLS, direktorio-eskaneatze masiboa, prozesu sortzea, partekatutako memorio anonimoa, seinale-motorra, eta `inotify` eta `pidfd`-n oindarritutako fitxeruren eta prozesuen azpik begiratzea.

Linux atzealde biko osaketa-mekanismoak ezberdinak dira, baina azpiko deitura-sistemak ia berdinak dira. Primitiba horiek toki bakar batean biltzeko, atzealdeak gertaera-zikloa eta kontratuko loturak bakarrik mantentzen ditu, nukleoen desberdintasunak `cfg`-k eta ezaugarri-iragazleek adierazten dituzte.

## Ezaugarri nagusiak

- Topologia irakurketa bakarrean: `probe_cpu_li`-k nukleok emandako mihise-lagina eta sysfs atributuak soilik irakurten ditu, kontaineraren cpuset eta `taskset` murrizketak berez aplikatzen dira; nuklo handiak eta txikiak, NUMA nodoak eta SMT nuklo-taldeak batera parseatzen dira, `LinuxTopo`-k eta `LinuxClock`-ek `Topology` eta `Clock` zuzenean inplementatzen dituzte.
- Nukloei lotzea eta erlojua bereizita: `pin_current`-k mihise-lagina eta memorio-estrategia ezartzen ditu, `confine_current`-k hila CPU talde batean murrizten du ordenatze-malgutasuna gordeta, `pin_verify`-k hil unekoak CPU helburuari bakarrik lotuta dagoen egiaztatzen du, `mono_now_ns`-k `CLOCK_MONOTONIC`-en nanosegundoak irakurten ditu.
- Nukleoko TLS-ak nukleo ABIa zuzenean mapatzen du: `TlsCryptoInfo` eta erregistro-klabeen hiru egitura `linux/tls.h`-ren byte-z-irabateko kokapenari jarraitzen diete, tamaina, lerrokatzea eta desplazamenduak konpilazio-giroko aldamenak berraztertzen dituzte, klabe-byteak deseraiketa unean volatile idazketarekin zerotzatzen dira. `probe_kernel_tls`-k prozesu barnean behin bakarrik detektzio-emaitza ezkutatzen du; klabearen instalazioa lortu ondoren posible dena egiten da `TLS_TX_ZEROCOPY_RO` (5.19+) eta `TLS_RX_EXPECT_NO_PAD` (6.0+) gaitzeko, nukleo zaharrak ukatu ez badu ere instalazioari ez dio eragin.
- Prozesu-mailako seinale-motorra: `sigaction` prozesatzaileak blokeorik gabeko generazio-zenbaketa zenbatu eta erregistratutako esnaile-deskribatzailean idazten du soilik; `LinuxSignalState`-k generazio bakoitzean entregak zaineko bitorretan finkatzen ditu, `0 -> 1` instalazioak eta `1 -> 0` berrezarpenak prozesu-kudeaketa bakarra partekatzen dute.
- Pasada bakarreko direktorio-eskaneatzea: `read_dir_bulk`-k deskribatzaile bakarrean `getdents64` bira egin eta sarrera bakoitza deskribatzaile bereko `statx`-rekin metadatuak osatzen ditu, nukleo zaharrak `fstatat`-ra itzultzen dira; `volume_info`-k `statfs` eta `FS_IOC_GETFLAGS`-rek espazioa eta letra-handi/txikien elkartzea erabakitzen dute.
- Konkurentziarik gabeko prozesu sortzea: bide-bilaketa, ingurune-elkarketa, parametro-enkodaketa, ondare-deskribatzaileen egiaztapena eta fluxo estandarraren konektorea `fork` aurretik betetzen dira; ondorengo prozesuak seinale asinko seguruak diren deitura-sistemak bakarrik erabiltzen ditu, `execve` huts egin balio close-on-exec akats-pipeline bidez bidaltzen da eta ondorengo prozesua berreskuratzen da.
- Finkatutako memorio partekatua anonimoa: `shm_create`-k `memfd_create`-rekin esleitzen eta `F_SEAL_SHRINK`-rekin finkatzen du, `/dev/shm` izen-bakarrikasuna eta puskalduren hondakinak saihesteko; `shm_from_raw`-k jabetza hartu aurretik deskribatzailearen balioztatzea egiaztatzen du.
- Deskribatzaile bakarreko azpik begiratzea: `LinuxDirWatch`-k `inotify` deskribatzaile ez-bloketea eta nukleoko watch identifikatzaile bakarra soilik ditu, gertaeren izenak byte zorrotzen arabera parseatzen dira; `open_pidfd` eta `reap_pidfd`-k `pidfd`-rekin ondorengo prozesuen amaiera zain egoten dira, nukleo zaharrak `waitpid`-ra itzultzen dira.

## Ezaugarri-iragazleak

│ Ezaugarriaren izena    │ Elkarrekin gaitutakoa         │ Gaitasun berria                                                                                       │
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
│ Lehenetsi ezaugarri hutsa │ Ez              │ `LinuxSysError`, `topo` modulea (topologia, nukloei lotzea, erloju monotonoa)                                            │
│ `fs`      │ `hio_posix/fs`   │ `read_dir_bulk`, `volume_info`                                                                  │
│ `ktls`    │ Ez               │ Ezaugarri hutsa; `SOL_TLS`, `TCP_ULP`, `TLS_*` konstanteak, erregistro-klabeen egiturak eta `install_ktls_key` Linux-en beti konpilatzen dira │
│ `proc`    │ Ez               │ `proc_spawn`, `proc_kill`                                                                       │
│ `shm`     │ Ez               │ `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 │
│ `signal`  │ `hio_posix/signal` │ `LinuxSignal`, `LinuxSignalState` eta berretaratutako `POSIX_SUPPORTED`                                │
│ `watch`   │ Ez               │ `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` │

Linux ez den helburuetan akats-modulua eta `LinuxSysError` soilik konpilatzen dira, gainerako moduluguz `cfg`-k baztertzen dira, crate-ak ondo eraikitzen du oraindik, gune osoko zatika egiaztapena errazteko.

## Fitxategi-nolakoa

- `src/lib.rs`: moduluen antolaketa eta ezaugarri-iragazleak.
- `src/error.rs`: `LinuxSysError` eta `IoError`-ra bihurketak.
- `src/topo.rs`: mihise-laginak, sysfs-eko nuklo handiak eta txikiak eta NUMA parseaketa, nukloei lotzea, `parse_cpu_list`, uneko CPU-a, `LinuxTopo`, `LinuxClock` eta `mono_now_ns`.
- `src/eventfd.rs`: Linux atzealde biko elkarrekin erabiltzen duten esnaile-zenbaketa sortu eta husteko.
- `src/volume.rs`: bloke-geometria bolumenetako eta letra-handi/txikien elkartzea detektatzeko, direktorio-eskaneatze masiboa eta munta-argazkiak elkarrekin erabiltzeko.
- `src/ktls.rs`: nukleoko TLS konstanteak, erregistro-klabeen egiturak, `probe_kernel_tls` eta `install_ktls_key` (Linux-en beti konpilatzen da, `ktls` ezaugarria hutsean mantentzen da mendekuen diagrama ortogonala mantentzeko).
- `src/signal.rs`: `sigaction` prozesatzailea, esnaile-deskribatzaileen tokia, prozesu-mailako erregistroa eta seinale-ehunak (`signal` ezaugarria).
- `src/fs_bulk.rs`: `getdents64` eskaneatze masiboa eta `statx` metadatuak (`fs` ezaugarria).
- `src/proc.rs`: konkurentziarik gabeko `fork`/`execve` sortzea, deskribatzaileen zuri-zerrenda eta seinale-entregak (`proc` ezaugarria).
- `src/shm.rs`: `memfd` memorio partekatuekin finkatutako esleipena, sarrera eta mapaketa (`shm` ezaugarria).
- `src/watch.rs`：`inotify` bidezko direktorioen jarraipena、`pidfd` bidezko prozesuen irteeraren itxaronaldia eta deskriptore gordinen inkesta-maskara（`watch` ezaugarria）；`drive_dir_watch`、`wait_proc_exit` eta `wait_raw_fd` funtzioek bi Linux backend-en artean geratzen diren itxaronaldi-fluxuen desberdintasunak biltzen dituzte.
- `src/mount.rs`: `/proc/self/mountinfo` argazkia, ordenatutako diferentzia eta munta-azpik begiratzea (`watch` ezaugarria).

## Erabilera eta interfazeak

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Nukleok mihise-laginak onartzen dituen nuklo logikoak bakarrik itzultzen du, kontaineraren cpuset eta taskset berez aplikatzen dira.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Hil unea nukloei lotu, eta irakurketa-egiaztapena egin.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Erloju monotonoa nanosegundoetan, jatorria arbitrarykoa, erloju bereko irakurketekin bakarrik konpara daiteke.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia eta erlojua

`probe_cpu_li`-k onartutako nuklo logikoak itzultzen ditu; `LinuxTopo`-k eta `LinuxClock`-ek `Topology` eta `Clock` inplementatzen dute hurrenez hurren. `pin_current`-k hila nukloei lotzen du, `confine_current`-k hila nuklo talde batean murrizten du ordenatze-malgutasuna gordeta, `pin_verify`-k irakurketa-egiaztapena egiten du.

### Nukleoko TLS

`TlsCryptoInfo` eta bidatze-jaso erregistro-klabeak `linux/tls.h`-ren kokapenari jarraitzen diete, `probe_kernel_tls`-k behin bakarrik detektzio-emaitza ezkutatzen du, `install_ktls_key`-k soinetan klabea instalatzen du.

### Direktorioen eta prozesuen azpik begiratzea

`LinuxDirWatch::open`-ek `inotify` azpik begiratzea sortzen du, `drain_event_li`-k byte zorrotzean parseatzen ditu gertaerak; `open_pidfd` eta `reap_pidfd`-k ondorengo prozesuen amaiera zain egoten dira, nukleo zaharrak `waitpid`-ra itzultzen dira.

### Memoria partekatua

`shm_create`-k `memfd_create`-rekin esleitzen eta `F_SEAL_SHRINK`-rekin finkatzen du, `shm_from_raw`-k deskribatzailea hartzeari aurretik balioztatzea egiaztatzen du.
