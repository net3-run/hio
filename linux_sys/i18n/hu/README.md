# hio_linux_sys

Az hio futtató Linuxra szűkült rendszerprimitív alapvetése, amelyet az `io_uring` befejezésorientált és az `epoll` készenlésjelző háttérfolyamatok egyaránt használnak: topológiafeltárás, monoton óra, mag TLS, könyvtár-kötet-olvasás, folyamatteremtés, névtelen közös memória, jelzési motor, valamint az `inotify` és `pidfd` alapú fájl- és folyamatafigyelés.

A két Linux háttérfolyamat befejezésmechanizmusa eltér, de az alapszintű rendszerhívások szinte azonosak. Ezeket a primitíveket egy központi pontba koncentráljuk; a háttérfolyamatok csupán az eseménykör és a szerződési kötés megtartására szorulnak, a mageltéréseket pedig a `cfg` és a feature-gate fejezi ki.

## Alapvető jellemzők

- A topológia egyetlen olvasással lekérdezhető: a `probe_cpu_li` kizárólag a mag által jelentett afinítási maszkot és a sysfs-tulajdonságokat olvassa; a konténer cpuset- és a `taskset`-korlátok természetesen érvénybe lépnek. A nagy/kis magok, a NUMA-csúcsok és az SMT-azonos magcsoportok együttesen feloldódnak, a `LinuxTopo` és a `LinuxClock` közvetlenül implementálja a `Topology` és a `Clock` interfészeket.
- A magkötés és az óra elkülönítése: a `pin_current` afinítási maszkot és memóriastratégiát állít be, a `confine_current` egy magcsoportra korlátozza a szálát, miközben fenntartja az ütemezési rugalmasságot, a `pin_verify` ellenőrzi, hogy a jelenlegi szál kizárólag a cél-CPU-hoz van-e kötve, a `mono_now_ns` pedig a `CLOCK_MONOTONIC` nanoszekundumos értékét olvassa.
- A mag TLS a mag ABI-ját változtatlanul tükrözi: a `TlsCryptoInfo` és a három rekordkulcs-szerkezet a `linux/tls.h` byte-pontos elrendezését követi; a méret, az igazítás és az eltolódás fordítási időbeli assert-ek által ellenőrizve van, a kulcs byte-ok pedig a destruktornál volatile írással törlésre kerülnek. A `probe_kernel_tls` folyamaton belüli gyorsítótárba helyez egy felderítési eredményt; a kulcs sikeres telepítése után törekszünk a `TLS_TX_ZEROCOPY_RO` (5.19+) és a `TLS_RX_EXPECT_NO_PAD` (6.0+) engedélyezésére, a régebbi mag elutasítása nem befolyásolja a telepítést.
- Folyamatszintű jelzési motor: a `sigaction` kezelő kizárólag zárolás nélküli generációs számlálót emel, és írásba hoz a regisztrált ébresztési leíróba; a `LinuxSignalState` generációnként láncon tartja a szállításokat a feldolgozásra váró bitre, a `0 -> 1` telepítés és a `1 -> 0` visszaállítás közös folyamatkezelési eljárást használ.
- Egy menetben végrehajtott könyvtárascan: a `read_dir_bulk` egy könyvtárleíróra kerékpályázva futtatta a `getdents64`-et, minden bejegyzésnél azonos leíróval `statx`-szel töltötte ki a metaadatot, régebbi magon `fstatat`-ra esik vissza; a `volume_info` a `statfs` és a `FS_IOC_GETFLAGS` alapján ítélkezik a szabad kapacitásról és a betűnagyság-egybenolvadásról.
- Versenyfeltétel-mentes folyamatteremtés: a kereshető útvonalak, a környezet ötvözése, a paraméterek kódolása, az örökölt leírók ellenőrzése és a standard csatornák bekötése mind a `fork` előtt megtörténik; a gyermekfolyamat kizárólag aszinkron jelzésbiztos rendszerhívásokat futtasson, az `execve` hiba pedig a close-on-exec hibacsöven keresztül adódik vissza, majd a gyermekfolyamatot begyűjtjük.
- Tömített névtelen közös memória: a `shm_create` a `memfd_create`-tel juttat, és `F_SEAL_SHRINK`-kel tömít, elkerülve a `/dev/shm` névütközéseket és a crash-maradványokat; a `shm_from_raw` a birtoklás átvehetősége előtt előbb teszteli a leíró érvényességét.
- Egy leíróval működő figyelés: a `LinuxDirWatch` csupán egy nem blokkoló `inotify` leírót és egy mag figyelő-azonosítót tart; az eseménynév nyers byte-okban oldódik fel; az `open_pidfd` és a `reap_pidfd` `pidfd`-vel várja a gyermekfolyamat kilépését, régebbi magon `waitpid`-re esik vissza.

## Feature-gate

| Feature név    | Együtt engedélyezve         | Új képesség                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Alapértelmezett üres feature | Nincs              | `LinuxSysError`, `topo` modul (topológia, magkötés, monoton óra)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nincs               | Üres feature; a `SOL_TLS`, `TCP_ULP`, `TLS_*` konstansok, a rekordkulcs-szerkezetek és az `install_ktls_key` Linuxon mindig fordítva van |
| `proc`    | Nincs               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Nincs               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` és az újrabemutatott `POSIX_SUPPORTED`                                |
| `watch`   | Nincs               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

A Linuxon kívüli célokon csupán a hibamodul és a `LinuxSysError` fordítva; a többi modul mind a `cfg`-vel kizárva, a crate normálisan buildelhető, így a teljes workspace szeletenkénti ellenőrzése is megvalósítható.

## Fájlelrendezés

- `src/lib.rs`: modul-szervezés és feature-gate.
- `src/error.rs`: `LinuxSysError` és az `IoError`-ra való konverzió.
- `src/topo.rs`: afinítási maszk, sysfs nagy/kis mag és NUMA feldolgozás, magkötés, `parse_cpu_list`, jelenlegi CPU, `LinuxTopo`, `LinuxClock` és `mono_now_ns`.
- `src/eventfd.rs`: a két Linux háttérfolyamat által közösen használt ébresztőszámláló létrehozása és ürítése.
- `src/volume.rs`: kötet blokkmérlet és betűnagyság-egybenolvadás-felderítés, a kötetes könyvtárascan és a mount-snapshot közös használatára.
- `src/ktls.rs`: mag TLS konstansok, rekordkulcs-szerkezetek, `probe_kernel_tls` és `install_ktls_key` (Linuxon mindig fordítva, a `ktls` feature üres marad a függőségi graf ortogonalitásának megőrzése érdekében).
- `src/signal.rs`: `sigaction` kezeltő, ébresztési leíró helyfoglalás, folyamat-szintű nyilvántartás és jelzési kezeli (a `signal` feature).
- `src/fs_bulk.rs`: `getdents64` kötetes scan és `statx` metaadat (a `fs` feature).
- `src/proc.rs`: versenyfeltétel-mentes `fork`/`execve` folyamatteremtés, leíró-fehőlista és jelzési szállítás (a `proc` feature).
- `src/shm.rs`: `memfd` tömített közös memória juttatás, importálás és leképezés (a `shm` feature).
- `src/watch.rs`: `inotify` könyvtárfigyelés, `pidfd` folyamatkilépésre való várakozás és nyers leíró poll maszk (`watch` funkció); a `drive_dir_watch`, a `wait_proc_exit` és a `wait_raw_fd` vonja össze a két Linux-háttér várakozási folyamataiban már csak fennmaradó különbségeket.
- `src/mount.rs`: `/proc/self/mountinfo` snapshot, rendezett diff és mount-figyelés (a `watch` feature).

## Használat és interfész

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Csak a mag afinítási maszkjával megengedett logikai magokat adja vissza; a konténer cpuset és a taskset természetesen érvénybe lép.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // A jelenlegi szál kötése, és visszaolvasásos ellenőrzés.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanoszekundumos óra, eredet tetszőleges, csak ugyanazon óra méréseivel összehasonlítható.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topológia és óra

A `probe_cpu_li` a megengedett logikai magokat adja vissza; a `LinuxTopo` és a `LinuxClock` a `Topology` és a `Clock` interfészeket implementálja. A `pin_current` a szál kötése, a `confine_current` egy magcsoportra korlátozza a szál, miközben fenntartja az ütemezési rugalmasságot, a `pin_verify` visszaolvasva ellenőrzi.

### Mag TLS

A `TlsCryptoInfo` és a küldési/fogadási rekordkulcsok a `linux/tls.h` elrendezését követik, a `probe_kernel_tls` egy felderítési eredményt gyorsítótáraz, az `install_ktls_key` pedig a szocketre telepíti a kulcsot.

### Könyvtár- és folyamatafigyelés

A `LinuxDirWatch::open` létrehoz egy `inotify` figyelést, a `drain_event_li` nyers byte-okban oldja fel az eseményeket; az `open_pidfd` és a `reap_pidfd` `pidfd`-vel várja a gyermekfolyamat kilépését, régebbi magon `waitpid`-re esik vissza.

### Közös memória

A `shm_create` a `memfd_create`-tel juttat és `F_SEAL_SHRINK`-kel tömít, a `shm_from_raw` a leíró átvevés előtt ellenőrzi annak érvényességét.
