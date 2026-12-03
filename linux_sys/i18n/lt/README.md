# hio_linux_sys

hio vykdymo aplinkos tik Linux skirtas sistemos primityvų pagrindas, kurį bendrai naudoja `io_uring` užbaigimu grindžiamas ir `epoll` pasirengimu grindžiamas posistemiai: topologijos nustatymas, monotoninis laikrodis, branduolio TLS, paketinis katalogų nuskaitymas, procesų paleidimas, anoniminė bendroji atmintis, signalų modulis ir failų bei procesų stebėjimas naudojant `inotify` ir `pidfd`.

Dviejuose Linux posistemiuose naudojami skirtingi užbaigimo mechanizmai, tačiau jų pagrindu veikiantys sistemos kviestiniai beveik vienodi. Sutelkus šiuos primityvus vienoje vietoje, posistemiuose lieka tik įvykių ciklai ir kontraktų susiejimai, o branduolio skirtumai išreiškiami `cfg` ir funkcijų požymių valdymu.

## Pagrindinės savybės

- Topologija nuskaitoma vienu kartu: `probe_cpu_li` nuskaito tik branduolio pateiktą priskyrimo kaukę ir sysfs atributus, todėl konteinerio cpuset ir `taskset` apribojimai automatiškai taikomi; kartu apdorojami dideli ir maži branduoliai, NUMA mazgai bei to paties branduolio SMT grupės, o `LinuxTopo` ir `LinuxClock` tiesiogiai įgyvendina `Topology` ir `Clock`.
- Prisegimas prie branduolių ir laikrodis atskirti: `pin_current` nustato priskyrimo kaukę ir atminties strategiją, `confine_current` leidžia gijai veikti tik nurodytoje CPU grupėje ir išlaiko planavimo lankstumą, `pin_verify` pakartotinai patikrina, ar dabartinė gija prisegta tik prie tikslinio CPU, o `mono_now_ns` grąžina `CLOCK_MONOTONIC` laiką nanosekundėmis.
- Branduolio TLS atkartoja branduolio ABI be pakeitimų: `TlsCryptoInfo` ir trijų tipų įrašų raktų struktūros išdėstytos baitas po baito pagal `linux/tls.h`, jų dydžius, lygiavimą ir poslinkius tikrina kompiliavimo meto patvirtinimai, o sunaikinant objektą rakto baitai užrašomi nuliais naudojant volatile rašymą. `probe_kernel_tls` proceso mastu kešuoja vieną nustatymo rezultatą; sėkmingai įdiegus raktą bandoma įjungti `TLS_TX_ZEROCOPY_RO` (5.19+) ir `TLS_RX_EXPECT_NO_PAD` (6.0+), o senesnio branduolio šių parinkčių atmetimas netrukdo rakto įdiegimui.
- Proceso mastu veikiantis signalų modulis: `sigaction` apdorotojas tik padidina be užrakto veikiantį kartų skaitiklį ir rašo į užregistruotą pažadinimo deskriptorių; `LinuxSignalState` pagal kartą užfiksuoja pristatymą laukimo bituose, o `0 -> 1` įdiegimas ir `1 -> 0` atkūrimas naudoja bendrą proceso signalų apdorojimo būseną.
- Katalogas nuskaitomas viena eiga: `read_dir_bulk` cikliškai kviečia `getdents64` su vienu katalogo deskriptoriumi, kiekvieno įrašo metaduomenis papildo `statx` tame pačiame deskriptoriuje, o senesniuose branduoliuose grįžtama prie `fstatat`; `volume_info` pagal `statfs` ir `FS_IOC_GETFLAGS` nustato vietos kiekį ir raidžių registro sutapatinimą.
- Procesai paleidžiami be lenktynių: kelio paieška, aplinkos sujungimas, argumentų kodavimas, paveldimų deskriptorių patikra ir standartinių srautų sujungimas atliekami prieš `fork`; antriniame procese naudojami tik sistemos kviestiniai, saugūs asinchroninių signalų kontekste, apie `execve` nesėkmę pranešama per close-on-exec klaidų kanalą, o antrinis procesas surenkamas.
- Užsandarinta anoniminė bendroji atmintis: `shm_create` paskiria atmintį naudodama `memfd_create` ir užsandarina ją su `F_SEAL_SHRINK`, taip išvengiant `/dev/shm` vardų konfliktų ir po žlugimo likusių objektų; `shm_from_raw` prieš perimdama deskriptoriaus nuosavybę patikrina jo tinkamumą.
- Stebėjimas vienu deskriptoriumi: `LinuxDirWatch` turi tik vieną neblokuojantį `inotify` deskriptorių ir vieną branduolio stebėjimo identifikatorių, o įvykių pavadinimai analizuojami kaip neapdoroti baitai; `open_pidfd` ir `reap_pidfd` naudoja `pidfd` antrinio proceso išėjimui laukti, o senesniuose branduoliuose grįžtama prie `waitpid`.

## Funkcijų požymių valdymas

| Požymio pavadinimas | Kartu įjungiama | Naujos galimybės |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Numatytasis tuščias požymis | Nėra | `LinuxSysError`, `topo` modulis (topologija, prisegimas prie branduolių, monotoninis laikrodis) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Nėra | Tuščias požymis; `SOL_TLS`, `TCP_ULP`, `TLS_*` konstantos, įrašų raktų struktūros ir `install_ktls_key` Linux sistemoje visada kompiliuojami |
| `proc` | Nėra | `proc_spawn`, `proc_kill` |
| `shm` | Nėra | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` ir pakartotinai eksportuojama `POSIX_SUPPORTED` |
| `watch` | Nėra | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Kai tikslas nėra Linux, kompiliuojamas tik klaidų modulis ir `LinuxSysError`, visus kitus modulius pašalina `cfg`, todėl crate vis tiek sėkmingai sukompiliuojamas ir patogu atlikti visos darbo srities tikrinimus atskiromis dalimis.

## Failų išdėstymas

- `src/lib.rs`: modulių struktūra ir funkcijų požymių valdymas.
- `src/error.rs`: `LinuxSysError` ir konvertavimas į `IoError`.
- `src/topo.rs`: priskyrimo kaukės, sysfs didelių ir mažų branduolių bei NUMA analizė, prisegimas prie branduolių, `parse_cpu_list`, dabartinis CPU, `LinuxTopo`, `LinuxClock` ir `mono_now_ns`.
- `src/eventfd.rs`: dviejų Linux posistemių bendrai naudojamo pažadinimo skaitiklio kūrimas ir ištuštinimas.
- `src/volume.rs`: tomo blokų geometrijos ir raidžių registro sutapatinimo nustatymas, bendrai naudojamas paketiniame katalogų nuskaityme ir prijungimų momentinėse kopijose.
- `src/ktls.rs`: branduolio TLS konstantos, įrašų raktų struktūros, `probe_kernel_tls` ir `install_ktls_key` (Linux sistemoje visada kompiliuojama, o `ktls` požymis paliekamas tuščias, kad priklausomybių grafas išliktų ortogonalus).
- `src/signal.rs`: `sigaction` apdorotojas, pažadinimo deskriptorių lizdai, proceso masto registras ir signalų valdiklis (`signal` požymis).
- `src/fs_bulk.rs`: `getdents64` paketinis nuskaitymas ir `statx` metaduomenys (`fs` požymis).
- `src/proc.rs`: `fork`/`execve` paleidimas be lenktynių, deskriptorių baltasis sąrašas ir signalų pristatymas (`proc` požymis).
- `src/shm.rs`: `memfd` užsandarintos bendrosios atminties paskirstymas, importavimas ir atvaizdavimas (`shm` požymis).
- `src/watch.rs`: `inotify` katalogų stebėjimas, `pidfd` proceso pabaigos laukimas ir neapdorotų deskriptorių apklausos maskė (`watch` funkcija); `drive_dir_watch`, `wait_proc_exit` ir `wait_raw_fd` sutelkia vienintelius likusius dviejų Linux back-endų laukimo eigos skirtumus.
- `src/mount.rs`: `/proc/self/mountinfo` momentinės kopijos, rūšiuotų įrašų skirtumų nustatymas ir prijungimų stebėjimas (`watch` požymis).

## Naudojimas ir sąsajos

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Grąžinami tik loginiai branduoliai, kuriuos leidžia branduolio priskyrimo kaukė; konteinerio cpuset ir taskset apribojimai automatiškai taikomi.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Prisegama dabartinė gija, o priskyrimas patikrinamas pakartotinai nuskaitant.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotoninis nanosekundžių laikrodis su savavališku atskaitos tašku; galima lyginti tik to paties laikrodžio rodmenis.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologija ir laikrodis

`probe_cpu_li` grąžina leidžiamus loginius branduolius; `LinuxTopo` ir `LinuxClock` atitinkamai įgyvendina `Topology` ir `Clock`. `pin_current` prisega giją, `confine_current` leidžia gijai veikti tik nurodytoje branduolių grupėje ir išlaiko planavimo lankstumą, o `pin_verify` pakartotinai nuskaito būseną ir ją patikrina.

### Branduolio TLS

`TlsCryptoInfo` ir siuntimo bei gavimo įrašų raktai išdėstomi pagal `linux/tls.h`, `probe_kernel_tls` kešuoja vieną nustatymo rezultatą, o `install_ktls_key` įdiegia raktą lizde.

### Katalogų ir procesų stebėjimas

`LinuxDirWatch::open` sukuria `inotify` stebėjimą, `drain_event_li` analizuoja įvykius pagal neapdorotus baitus; `open_pidfd` ir `reap_pidfd` laukia antrinio proceso išėjimo, o senesniuose branduoliuose grįžtama prie `waitpid`.

### Bendroji atmintis

`shm_create` paskiria atmintį naudodama `memfd_create` ir užsandarina ją su `F_SEAL_SHRINK`, o `shm_from_raw` prieš perimdamas deskriptorių patikrina jo tinkamumą.
