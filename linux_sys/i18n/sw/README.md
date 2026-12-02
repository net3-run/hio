# hio_linux_sys

Msingi wa kizungusho cha mfumo cha Linux katika hio runtime, kinavyotumika pamoja na backend ya kamilisho `io_uring` na backend ya ukaribu `epoll`: ushonjo wa topolojia, saa ya monotoniki, TLS ya kernel, uscani wa kikundi wa direktori, kuzalisha prosesi, kumbukumbu pamoja isiyoitwa jina, injini ya alama, pamoja na usikivu wa faili na prosesi uliotegemea `inotify` na `pidfd`.

Mekaniki za kamilisho za backend mbili za Linux hazifanani, lakini viteto vya mfumo chini viko karibu sawa. Kusadili kizungusho hiki mahali mmoja, backend zinaachwa zikiwa na mzunguko wa matukio na kiunga cha ahadi, tofauti za kernel zinaonyeshwa kupitia `cfg` na ngao za sifa.

## Sifa kuu

- Topolojia inasomwa mara moja: `probe_cpu_li` inasoma tu maski ya utulivu na sifa za sysfs zinazoripotiwa na kernel, kizuizi cha cpuset cha kontena na `taskset` linaaathiriwa moja kwa moja; vituvi vya ukubwa, nodi za NUMA na kundi la kioti moja la SMT humchambuliwa kwa pamoja, `LinuxTopo` na `LinuxClock` zinakidhi `Topology` na `Clock` moja kwa moja.
- Kuweka kwenye kioti na saa zimegarizwa: `pin_current` huweka maski ya utulivu na utaratibu wa kumbukumbu, `confine_current` huzidisha thread kwenye kundi la CPU lakini huweka utulivu wa mpangaaji, `pin_verify` huthibitisha tena kuwa thread ya sasa imeunganishwa kwenye CPU dhaifu pekee, `mono_now_ns` inasoma `CLOCK_MONOTONIC` kwa nanosekondi.
- TLS ya kernel inalinganisha ABI ya kernel kama inavyo: `TlsCryptoInfo` na muundo mitatu wa fungu la rekodi zimepangwa kwa bayeti kulingana na `linux/tls.h`, ukubwa, mpangilio na mzunguko vinahakikiwa kwa dhahiri za wakati wa kuuza, fungu la fungu linazifuswa kwa uandishi wa volatile wakati wa kutoweka. `probe_kernel_tls` inahifadhi matokeo ya ushonjo mara moja ndani ya prosesi; baada ya usajili wa fungu kufanikiwa, inajaribu kuwasha `TLS_TX_ZEROCOPY_RO` (5.19+) na `TLS_RX_EXPECT_NO_PAD` (6.0+), kernel ya kale inayokataa haipigwi sawa na usajili.
- Injini ya alama ya kiwango cha prosesi: msimamizi wa `sigaction` huongeza tu hesabu ya zamu isiyozuiliwa na kuandika katika maelezo ya kutawala yaliyorejistrishwa; `LinuxSignalState` inasimama alama kwenye nafasi ya kutegemsha kwa kila zamu, usajili wa `0 -> 1` na urejesho wa `1 -> 0` wanaendelea pamoja na utambuzi mmoja wa prosesi.
- Uscani wa mara moja wa direktori: `read_dir_bulk` huzungusha `getdents64` kwenye maelezo mmoja ya direktori, kila kipochi kinakamilishwa na metadata kupitia `statx` kwenye maelezo hayo, kernel ya kale inatawala kwa `fstatat`; `volume_info` inatumiwa na `statfs` na `FS_IOC_GETFLAGS` kuthibitisha nafasi na kupanga herufi.
- Kuzalisha prosesi bila ushindani: utafutaji wa njia, mchanganyiko wa mazingira, upakuzi wa vipengele, uhakiki wa maelezo ya urithi na uunganishaji wa michanjo ya msingi vyote vimekamilika kabla ya `fork`; mtoto anatumia vitendo tu vya mfumo vilivyo salama kwa alama za asynkroni, kushindwa kwa `execve` hurudiwa kupitia paimu ya hitilafu ya close-on-exec na mtoto anakamatwa.
- Kumbukumbu pamoja isiyoitwa jina iliyofungwa: `shm_create` hutumia `memfd_create` kugawanya na kufunga kwa `F_SEAL_SHRINK`, kuzuia mgongano wa jina kwenye `/dev/shm` na mabaki ya uwezo; `shm_from_raw` inahakiki ustawi wa maelezo kabla ya kuchukua mamlaka.
- Usikivu kwa maelezo mmoja: `LinuxDirWatch` inabeba tu maelezo mmoja ya `inotify` ya kutokuwa na kupigana na kiambishi mmoja cha usikivu wa kernel, jina la tukio linachambuliwa kwa bayeti asili; `open_pidfd` na `reap_pidfd` zinatumia `pidfd` kusubiri kumalizika kwa mtoto, kernel ya kale inatawala kwa `waitpid`.

## Ngao za sifa

| Jina la sifa    | Huanzisha pamoja   | Uwezo mpya                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Sifa tupu ya chaguo-msingi | Hapana         | `LinuxSysError`, moduli ya `topo` (topolojia, kuweka kioti, saa ya monotoniki)                       |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Hapana           | Sifa tupu; konstanti za `SOL_TLS`, `TCP_ULP`, `TLS_*`, muundo wa fungu la rekodi na `install_ktls_key` huzaishwa kwenye Linux daima |
| `proc`    | Hapana           | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Hapana           | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` na kuwasilisha upya `POSIX_SUPPORTED`                          |
| `watch`   | Hapana           | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Lengo la kutosi Linux huzaisha moduli ya hitilafu na `LinuxSysError` tu, moduli zingine zote zimeondolewa na `cfg`, crate bado inaweza kujengwa kwa kawaida, inakufikisha na ukaguzi wa kufilimi kila mahali.

## Mpangilio wa faili

- `src/lib.rs`: muundo wa moduli na ngao za sifa.
- `src/error.rs`: `LinuxSysError` na mabadiliko kwenda `IoError`.
- `src/topo.rs`: maski ya utulivu, uchambuzi wa vituvi vya ukubwa vya sysfs na NUMA, kuweka kioti, `parse_cpu_list`, CPU ya sasa, `LinuxTopo`, `LinuxClock` na `mono_now_ns`.
- `src/eventfd.rs`: kuzalisha na kupuuza kiasi cha kutawala kinachotumika pamoja na backend mbili za Linux.
- `src/volume.rs`: uchambuzi wa jiometri ya kibao cha voliamu na kupangwa herufi, kwa uscani wa kikundi wa direktori na picha ya kuunganisha.
- `src/ktls.rs`: konstanti za TLS ya kernel, muundo wa fungu la rekodi, `probe_kernel_tls` na `install_ktls_key` (huzaishwa daima kwenye Linux, sifa ya `ktls` inabaki tupu ili kudumisha mstari wa kufanya kazi).
- `src/signal.rs`: msimamizi wa `sigaction`, nafasi za maelezo ya kutawala, rejista ya kiwango cha prosesi na mikono ya alama (sifa ya `signal`).
- `src/fs_bulk.rs`: uscani wa kikundi wa `getdents64` na metadata ya `statx` (sifa ya `fs`).
- `src/proc.rs`: kuzalisha bila ushindani cha `fork`/`execve`, orodha ya maelezo ya kuridhimiwa na kuleta alama (sifa ya `proc`).
- `src/shm.rs`: mgawanyo, ukaguzi na ramani ya kumbukumbu pamoja iliyo fungwa ya `memfd` (sifa ya `shm`).
- `src/watch.rs`: ufuatiliaji wa saraka wa `inotify`, kungojea mchakato kumalizika kwa `pidfd` na maski ya upollaji wa kielezo ghafi (kipengele cha `watch`); `drive_dir_watch`, `wait_proc_exit` na `wait_raw_fd` huunganisha tofauti zilizobaki za mtiririko wa kungojea kati ya backend mbili za Linux
- `src/mount.rs`: picha ya `/proc/self/mountinfo`, tofauti iliyopangwa na usikivu wa kuunganisha (sifa ya `watch`).

## Matumizi na vichujio

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Inarudi kioti cha mantiki kinachoruhusiwa na maski ya utulivu ya kernel, kizuizi cha cpuset cha kontena na taskset linaathiriwa moja kwa moja.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Inaunganisha thread ya sasa, na kuthibitisha upya.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Saa ya nanosekondi ya monotoniki, chanzo chala isiyo na maana, inaweza kulinganishwa tu na somo la saa ile ile.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topolojia na saa

`probe_cpu_li` inarudi kioti cha mantiki kinachoruhusiwa; `LinuxTopo` na `LinuxClock` zikikidhi `Topology` na `Clock` tofauti. `pin_current` inaunganisha thread, `confine_current` huzidisha thread kwenye kundi la kioti na kuweka utulivu wa mpangaaji, `pin_verify` inathibitisha upya.

### TLS ya kernel

`TlsCryptoInfo` na fungu la rekodi la kumzindua na kupokea limepangwa kulingana na `linux/tls.h`, `probe_kernel_tls` inahifadhi matokeo ya ushonjo mara moja, `install_ktls_key` husajili fungu kwenye soketi.

### Usikivu wa direktori na prosesi

`LinuxDirWatch::open` inaunda usikivu wa `inotify`, `drain_event_li` inachambua tukio kwa bayeti asili; `open_pidfd` na `reap_pidfd` zinasubiri kumalizika kwa mtoto, kernel ya kale inatawala kwa `waitpid`.

### Kumbukumbu pamoja

`shm_create` hutumia `memfd_create` kugawanya na kufunga kwa `F_SEAL_SHRINK`, `shm_from_raw` inahakiki ustawi wa maelezo kabla ya kuchukua mamlaka.
