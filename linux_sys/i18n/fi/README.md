# hio_linux_sys

hio-tulkkarin Linuxiin omistettu järjestelmäprimitiivien alakerros, jota yhteisesti käyttävät `io_uring`-suoritusvalmiuspohjainen backend ja `epoll`-valmiuspohjainen backend: topologian havaitseminen, monotoninen kello, ydintason TLS, hakemiston massaskeenaus, prosessin perustaminen, nimetön yhteismuisti, signaali-moottori sekä `inotify`- ja `pidfd`-perusteinen tiedostojen ja prosessien seuranta.

Kummankin Linux-backendin suoritusvalmiusmekanismi eroaa, mutta alempiarvoiset järjestelmäpuhelut ovat lähes identtiset. Primitiivien keskittäminen yhteen kohteeseen takaa, että backendit sisältävät vain tapahtulosyklin ja rajapintasopimuksen; ydintason erot ilmaistaan `cfg`-konfiguraation ja ominaisuusovituksen avulla.

## Ydintoiminnot

- Topologia luetaan kerralla: `probe_cpu_li` lukee ainoastaan ytimen ilmoittaman läheisyysmaskin ja sysfs-ominaisuudet; kontin cpuset- ja `taskset`-rajoitukset tulevat automaattisesti voimaan; suuret ja pienet ydint, NUMA-solmut ja SMT-samatydinyhteisöt tulkitaan yhdessä; `LinuxTopo` ja `LinuxClock` toteuttavat suoraan `Topology`- ja `Clock`-rajapinnat.
- Ydinsidonta ja kello ovat erillään: `pin_current` asettaa läheisyysmaskin ja muististrategian, `confine_current` rajaa säieen CPU-ryhmään säilyttäen aikataulutusjoustavuuden, `pin_verify` tarkistaa, onko nykyinen säie sidottu vain kohde-CPU:lle, ja `mono_now_ns` lukee `CLOCK_MONOTONIC`-nanosekunnit.
- Ydintason TLS peilaa ydin-ABI:n sellaisenaan: `TlsCryptoInfo` ja kolme kirjaimen avainrakennetta on jäsennetty `linux/tls.h`:n tavutavuisen asettelon mukaisesti; koko, tasaus ja siirrot tarkistetaan käännösvaiheen vakuutteilla, ja avainbytesit nollataan volatile-kirjoituksella tuotaessaan. `probe_kernel_tls` säilyttää prosessin sisällä yhden tunnistustuloksen välimuistissa; avainasennuksen onnistumisen jälkeen pyritään aktivoimaan `TLS_TX_ZEROCOPY_RO` (5.19+) ja `TLS_RX_EXPECT_NO_PAD` (6.0+), mutta vanhan ytimen hylkäys ei vaikuta asennukseen.
- Prosessitason signaali-moottori: `sigaction`-käsittelijä vain lisää lukottoman sukupolven laskentaa ja kirjoittaa rekisteröidyn herätysdeskriptoria; `LinuxSignalState` lukitsee toimituksen sukupolven mukaan käsittelemättömäksi merkiksi, ja `0 -> 1` -asennus sekä `1 -> 0` -palautus jakavat yhden prosessin käsittelytavan.
- Yksivaiheinen hakemistoskeenaus: `read_dir_bulk` loopittaa `getdents64`-kutsuja yhden hakemistodeskriptorin päällä; jokainen merkintä täydennetään metatiedolla samasta deskriptorista `statx`:lla, ja vanha ydin palaa `fstatat`:iin; `volume_info` määrittää tilan ja kirjainmerkkien kohtuuduksen `statfs`:n ja `FS_IOC_GETFLAGS`:n avulla.
- Kilpailuvapaa prosessin perustaminen: polun haku, ympäristön yhdistäminen, parametrien koodaus, perityn deskriptorin validointi ja standardivirtojen kytkentä suoritetaan kaikki ennen `fork`-kutsua; tytäraprosessi käyttää vain asynkronisia signaaleja turvallisia järjestelmäpuheluita, ja `execve`:n epäonnistuessa virhe välitetään close-on-exec -virheroan, jolloin tytäraprosessi siivotaan.
- Lukittu nimetön yhteismuisti: `shm_create` varaa muistia `memfd_create`:lla ja lukitsii sen `F_SEAL_SHRINK`-tiivisteellä, välttäen `/dev/shm`-nimiryhmiä ja kaatumisjäämiä; `shm_from_raw` tarkistaa deskriptorin kelvollisuuden ennen omistajuuden ottamista haltuun.
- Yksideskriptorinen seuranta: `LinuxDirWatch` pitää vain yhden ei-estävän `inotify`-deskriptorin ja yhden ydintason seurantatunnisteen; tapahtuman nimeä tulkitaan alkuperäisistä tavuista; `open_pidfd` ja `reap_pidfd` odottavat tytäraprossessin päättymistä `pidfd`:n kautta, ja vanha ydin palaa `waitpid`:iin.

## Ominaisuusovitus

| Ominaisuuden nimi | Yhdessä aktivoituva | Uudet toiminnot |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Oletusarvoinen tyhjä ominaisuus | Ei | `LinuxSysError`, `topo`-moduuli (topologia, ydinsidonta, monotoninen kello) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Ei | Tyhjä ominaisuus; `SOL_TLS`, `TCP_ULP`, `TLS_*` -vakiot, kirjainten avainrakenteet ja `install_ktls_key` käännetään Linuxissa aina |
| `proc` | Ei | `proc_spawn`, `proc_kill` |
| `shm` | Ei | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` ja uudelleen-vienti `POSIX_SUPPORTED` |
| `watch` | Ei | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Linuxia muita alustoja varten käännetään vain virheosasto ja `LinuxSysError`; loput moduulit suljetaan pois `cfg`:n avulla. Kulu rakentaa silti normaalisti, mikä helpottaa koko työpisteen viipaleetarkastelut.

## Tiedostorakenne

- `src/lib.rs`: moduulien organisaatio ja ominaisuusovitus.
- `src/error.rs`: `LinuxSysError` ja sen muuntaminen `IoError`:iksi.
- `src/topo.rs`: läheisyysmaski, sysfs-suurpienet ydin ja NUMA-tulkinta, ydinsidonta, `parse_cpu_list`, nykyinen CPU, `LinuxTopo`, `LinuxClock` ja `mono_now_ns`.
- `src/eventfd.rs`: molempien Linux-backendien yhteinen herätyslaskurin luonti ja tyhjennys.
- `src/volume.rs`: volyymin lohkometria ja kirjainmerkkien kohtuuduksen tunnistus, yhteinen massahakemistoskeenaaukselle ja kiinnitysnäkymälle.
- `src/ktls.rs`: ydintason TLS-vakiot, kirjainten avainrakenteet, `probe_kernel_tls` ja `install_ktls_key` (käännetään Linuxissa aina; `ktls`-ominaisuus pidetään tyhjänä riippuvuuskuvalle ortogonaalisuuden säilyttämiseksi).
- `src/signal.rs`: `sigaction`-käsittelijä, herätysdeskriptorin paikat, prosessitason rekisteri ja signaalikäsittelimet (`signal`-ominaisuus).
- `src/fs_bulk.rs`: `getdents64`-massaskeenaus ja `statx`-metatiedot (`fs`-ominaisuus).
- `src/proc.rs`: kilpailuvapaa `fork`/`execve`-perustaminen, deskriptorin valkoluettelo ja signaalitoimitus (`proc`-ominaisuus).
- `src/shm.rs`: `memfd`-tiivisteiden varaaminen, tuonti ja kartoitus (`shm`-ominaisuus).
- `src/watch.rs`: `inotify`-hakemistovalvonta, `pidfd`-prosessin lopetuksen odotus ja raa'an tiedostokuvauksen poll-maski (`watch`-ominaisuus); `drive_dir_watch`, `wait_proc_exit` ja `wait_raw_fd` kokoavat yhteen kahden Linux-taustatoteutuksen ainoat jäljellä olevat odotusprosessin erot.
- `src/mount.rs`: `/proc/self/mountinfo`-näkymän otanta, jäsennellinen erokohtaistus ja kiinnitysseuranta (`watch`-ominaisuus).

## Käyttö ja rajapinta

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Palaa vain ydintason läheisyysmaskin sallimat logiikkaydint; kontin cpuset ja taskset tulevat automaattisesti voimaan.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Sidon nykyisen säleen ja tarkista uudelleen.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotoninen nanosekunnikello, alkupiste mielivaltaista, vertailtava vain saman kellon lukemien kanssa.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia ja kello

`probe_cpu_li` palauttaa sallitut logiikkaydint; `LinuxTopo` ja `LinuxClock` toteuttavat `Topology`- ja `Clock`-rajapinnat. `pin_current` sitoo säleen, `confine_current` rajaa säleen CPU-ryhmään säilyttäen aikataulutusjoustavuuden, ja `pin_verify` tarkistaa uudelleen.

### Ydintason TLS

`TlsCryptoInfo` ja lähetys- ja vastaanottokirjaimen avain on `linux/tls.h` -asettelun mukaisesti; `probe_kernel_tls` säilyttää yhden tunnistustuloksen välimuistissa; `install_ktls_key` asennettaa avaimen sokkeliin.

### Hakemiston ja prosessin seuranta

`LinuxDirWatch::open` luo `inotify`-seurannan, ja `drain_event_li` tulkitsee tapahtumat alkuperäisistä tavuista; `open_pidfd` ja `reap_pidfd` odottavat tytäraprossessin päättymistä, ja vanha ydin palaa `waitpid`:iin.

### Yhteismuisti

`shm_create` varaa muistia `memfd_create`:lla ja lukitsii sen `F_SEAL_SHRINK`-tiivisteellä; `shm_from_raw` tarkistaa deskriptorin kelvollisuuden ennen sen ottamista haltuun.
