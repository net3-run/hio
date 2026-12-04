# hio_linux_sys

hio runtime Linuxi spetsiifiline süsteemiprimitiivide alus, mida jagavad nii `io_uring` lõpetuspõhine kui ka `epoll` valmisolekupõhine tagapoolne: topoloogia tuvastus, monotoonne kell, kärna TLS, kausta massskaneerimine, protsesside tuletamine, anonüümne jagatud mälu, signaalimootor ning `inotify` ja `pidfd` baasil toimiv faili- ja protsessiuurija.

Kahel Linuxi tagapoolsel on lõpetusmehhanismid erinevad, aga aluses olevad süsteemikutsed on peaaegu identsed. Need primitiivid on koondatud ühte kohta, tagapoolsed hoiavad ainult sündmuse tsüklit ja lepingusidumist, kärna erinevusi väljendatakse `cfg` ja funktsioonidega juhtimise kaudu.

## Põhiomadused

- Topoloogia loetakse ühe korraga ära: `probe_cpu_li` loeb ainult kärna teatatud afiinsusmaske ja sysfs atribuudid, konteineri cpuset ja `taskset` piirangud kehtivad loomulikult; suured/väikesed tuumad, NUMA sõlmud ja SMT samatuumarühmad analüüsitakse korraga, `LinuxTopo` ja `LinuxClock` teostavad otseselt `Topology` ja `Clock`.
- Tuumasidevõtmine ja kell on lahutatud: `pin_current` määrab afiinsusmaski ja mälu strateegia, `confine_current` piirab lõime ühele tuumade hulgale, säilitades skelleerimise paindlikkust, `pin_verify` kinnitab, kas praegune lõim on seotud ainult sihttuumaga, `mono_now_ns` loeb `CLOCK_MONOTONIC` nanosekundid.
- Kärna TLS kaardistab kärna ABI originaalkujul: `TlsCryptoInfo` ja kolm salajavõtme rekordistruktuuri on paigutatud `linux/tls.h` järgi baidi kaupa, mõõtmed, joondus ja nihked valideeritakse kompileerimisaegsete assertidega, salajavõtme baidid nullitakse destruktori käigus volatile kirjutusega. `probe_kernel_tls` peab protsessi sees ühe kord tuvastuse tulemuse; salajavõtme paigaldamise õnnestumisel püütakse lubada `TLS_TX_ZEROCOPY_RO` (5.19+) ja `TLS_RX_EXPECT_NO_PAD` (6.0+), vanematel kärnael keeldumine ei takista paigaldamist.
- Protsessitasandi signaalimootor: `sigaction` käsitleja ainult suurendab lukustusvaba põlvkonna loendurit ja kirjutab registreeritud äratuse kirjeldajasse; `LinuxSignalState` paistab esitused põlvkondade järgi ooteoleku bitidele, `0 -> 1` paigaldamine ja `1 -> 0` taastamine jagavad üht protsessitasandi käsitlemist.
- Ühe läbisõiduga kausta skaneerimine: `read_dir_bulk` kordab `getdents64` ühel kaustakirjeldajal, iga kirje täidab metaandmed sama kirjeldaja kaudu `statx`-iga, vanemal kärnael taandub `fstatat`-ile; `volume_info` määrab `statfs` ja `FS_IOC_GETFLAGS` kaudu koha ja kirjavormi voltimise.
- Konfliktivaba protsesside tuletamine: otsimisradade otsing, keskkonna liitmine, parameetrite kodeerimine, pärandatud kirjeldajate valideerimine ja standardvoo seotus viiakse lõpule enne `fork`-i; tütarprotsess kasutab ainult asünkroonse signaaliga turvalisi süsteemikutsed, `execve` ebaõnnestumisel veakood edastatakse close-on-exec veajuhiku kaudu ja tütarprotsess korjatakse.
- Pitseeritud anonüümne jagatud mälu: `shm_create` jagab `memfd_create` abil ja pitseerib `F_SEAL_SHRINK`-iga, vältides `/dev/shm` nimekonflikti ja kriisiajajääke; `shm_from_raw` tuvastab kirjeldaja kehtivsuse enne omandusse võtmist.
- Ühe kirjeldajaga jälgimine: `LinuxDirWatch` hoiab ainult üht mitteblokeerivat `inotify` kirjeldajat ja ühte kärna watch-silti, sündmuste nimed parsitakse toorete baitudega; `open_pidfd` ja `reap_pidfd` ootavad `pidfd` abil tütarprotsessi lõpetamist, vanemal kärnael taandub `waitpid`-ile.

## Funktsioonipordid

| Funktsiooni nimi | Kaasamääratud | Uus võimekus |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Vaikimisi tühi funktsioon | Puudub | `LinuxSysError`, `topo` moodul (topoloogia, tuumasidevõtmine, monotoonne kell) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Puudub | Tühi funktsioon; `SOL_TLS`, `TCP_ULP`, `TLS_*` konstandid, salajavõtme rekordistruktuurid ja `install_ktls_key` kompileeritakse Linuxil alati |
| `proc` | Puudub | `proc_spawn`, `proc_kill` |
| `shm` | Puudub | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` ja uuesti eksporditud `POSIX_SUPPORTED` |
| `watch` | Puudub | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Mittekak Linuxi sihtidele kompileeritakse ainult veamoodul ja `LinuxSysError`, ülejäänud moodulid on kõik `cfg` kaudu välja jäetud, crate edendab endiselt normaalselt, mis lihtsustab kogu tööalaliigese tükikontrolli.

## Failide paigutus

- `src/lib.rs`: moodulite korraldus ja funktsioonipordid.
- `src/error.rs`: `LinuxSysError` ja teisenduseks `IoError`-ile.
- `src/topo.rs`: afiinsusmaskid, sysfs suure/väikese tuuma ja NUMA analüüs, tuumasidevõtmine, `parse_cpu_list`, praegune CPU, `LinuxTopo`, `LinuxClock` ja `mono_now_ns`.
- `src/eventfd.rs`: kahel Linuxi tagapoolsel jagatud äratuse loenduri loomine ja tühjendamine.
- `src/volume.rs`: vööndi blokeogeomeetria ja kirjavormi voltimise tuvastus, mida kasutavad massikaustaskaneerimine ja kinnituste snapshoot.
- `src/ktls.rs`: kärna TLS konstandid, salajavõtme rekordistruktuurid, `probe_kernel_tls` ja `install_ktls_key` (Linuxil alati kompileeritav, `ktls` funktsioon jääb tühjaks, et hoida sõltuvusgraafi ortogonaalsust).
- `src/signal.rs`: `sigaction` käsitleja, äratuse kirjelduse kohad, protsessitasandi registreer ja signaalikäsitlus (funktsioon `signal`).
- `src/fs_bulk.rs`: `getdents64` massskaneerimine ja `statx` metaandmed (funktsioon `fs`).
- `src/proc.rs`: konfliktivaba `fork`/`execve` tuletamine, kirjeldajate valgenimekiri ja signaalide esitamine (funktsioon `proc`).
- `src/shm.rs`: `memfd`-ga pitseeritud jagatud mälupunkti jagamine, import ja kaardistamine (funktsioon `shm`).
- `src/watch.rs`: `inotify` kataloogi jälgimine, `pidfd` protsessi väljumise ootamine ja toore failideskriptori küsitlusmask (`watch` funktsioon); `drive_dir_watch`, `wait_proc_exit` ja `wait_raw_fd` koondavad kahe Linuxi backendi ainsad allesjäänud ootamisvoo erinevused.
- `src/mount.rs`: `/proc/self/mountinfo` snapshoot, sorteeritud diferentsiaalne analüüs ja kinnitusteuring (funktsioon `watch`).

## Kasutus ja liides

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Tagastab ainult kärna afiinsusmaski lubatud loogilised tuumad, konteineri cpuset ja taskset kehtivad loomulikult.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Sidub praeguse lõime ning loeb tagasi kinnituse.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotoonne nanosekundikell, alguspunkt suvaline, võrdelis ainult sama kella lugemiste.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloogia ja kell

`probe_cpu_li` tagastab lubatud loogilised tuumad; `LinuxTopo` ja `LinuxClock` teostavad vastavalt `Topology` ja `Clock`. `pin_current` sidub lõime, `confine_current` piirab lõime ühele tuumade hulgale, säilitades skelleerimise paindlikkust, `pin_verify` loeb tagasi kinnituse.

### Kärna TLS

`TlsCryptoInfo` ja saatmis-/vastuvõtusalajavõtme rekordid on paigutatud `linux/tls.h` järgi, `probe_kernel_tls` peab ühe kord tuvastuse tulemuse, `install_ktls_key` paigaldab salajavõtme sokil.

### Kausta ja protsessiuring

`LinuxDirWatch::open` loob `inotify` uuringu, `drain_event_li` parsib sündmused toorete baitudega; `open_pidfd` ja `reap_pidfd` ootavad tütarprotsessi lõpetamist, vanemal kärnael taandub `waitpid`-ile.

### Jagatud mälu

`shm_create` jagab `memfd_create` abil ja pitseerib `F_SEAL_SHRINK`-iga, `shm_from_raw` valideerib kirjeldaja kehtivsuse enne omandusse võtmist.
