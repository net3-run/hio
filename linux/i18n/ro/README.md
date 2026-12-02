# hio_linux

Backend-ul Linux al runtime-ului hio, care oferă atât un ciclu de evenimente de completere cu `io_uring`, cât și un ciclu de evenimente de gata-șimțire cu `epoll`, furnizând circuitului de execuție monocor: detecție topologică, trezire inter-fire, sloturi de fișiere fixe, TCP, TLS de nucleu, procesare UDP pe loturi cu agregare de segmente, socluri de domeniu Unix și primitive asincrone de fișiere.

Un produs publicat alege backend-ul automat în funcție de mediul de execuție: nucleele noi folosesc `io_uring`, nucleele vechi sau containerele restrânse revin la `epoll`. Cele două cicluri împărtășesc același set de tipuri publice; `LinuxDriver` și fiecare mâner sunt enumerații ale backend-ului la momentul compilării, iar stratul de protocol nu trebuie să conștie de implementarea reală.

Cererile de tip completere din nucleu dețin zona de memorie tampon și starea descriptorului până la returnare, iar firele de sistem obișnuite nu aparțin niciunui inel. `hio_linux` fixează instanțele de inel, sloturile în curs și piscinele de memorie tampon pe un singur nucleu de lucru, împărtășind inter-fire doar mânerul de trezire `LinuxWake`; trezirea folosește prioritar semnalul atomic de trezire partajat, iar nucleele de lucru din același proces pot livra direct evenimente de completare prin inelul de mesaje.

## Funcționalități cheie

- Adaptare automată dual-backend: `LinuxBackend` distinge modul automat, forțat `io_uring` și forțat `epoll`; modul automat stochează concluzia de detecție într-o cache tri-stare la nivel de proces (necunoscut, disponibil, indisponibil). Când este necunoscut, se verifică mai întâi `io_uring_disabled`, apoi se creează efectiv un inel – succesul marchează disponibil, refuzul de capacitate marchează indisponibil; când este disponibil, se creează inelul direct, iar dacă este dezactivat la runtime se marchează ca indisponibil; când este indisponibil, se folosește direct `epoll`. O lipsură tranzitorie de resurse provoacă doar revenire, fără a modifica cache-ul.
- Revenire imediată la eșec: când `io_uring_setup` returnează `ENOSYS`, `EPERM`, `EACCES` sau `EINVAL`, se marchează ca permanent indisponibil și se comută la `epoll`; sistemele cu `io_uring_disabled=2` nu sunt investigate. Celelalte erori, în afara lipsurilor tranzitorii, sunt transmise neschimbate și nu sunt stocate în cache.
- Erori imediate inter-backend: transmiterea unui soclu sau fișier din ciclul `epoll` către driverul `io_uring` produce `InvalidInput`, fără a atinge descriptorii care nu aparțin acelui ciclu.
- Interfață de nucleu fără încapsulare: intrările cozii de submitere, intrările cozii de completare și anteturile partajate ale inelului sunt mappate byte cu byte conform ABI-ului de nucleu, validate prin aserțiuni de dimensiune și deplasare la nivel de compilare, fără bibliotecă de încapsulare terță parte.
- Negociere progresivă a funcțiilor: inițializarea inelului retrage fanioanele `EINVAL` în funcție de nivelul de suport al versiunii de nucleu; sondarea codurilor de operație și înregistrarea descriptorilor de inel se activează la cel mai bun efort, cu retragere pe calea generică când nu sunt disponibile.
- Trezire hibridă între nuclee: `LinuxWake` deține fanionul de trezire, `eventfd` și descriptorul inelului țintă; când nucleul țintă nu doarme, nu se declanșează apel de sistem; între nucleele de lucru se preferă livrarea fără maner prin `IORING_OP_MSG_RING`, iar firele obișnuite se retrag pe `eventfd`.
- Anulare asincronă și reclaim al orfanilor: `OpFuture`, când starea în curs este abandonată, transferă proprietatea bufferului către contextul slotului și înșirează anularea asincronă; după întoarcerea întârziată a nucleului, eliberează bufferul, blocul împrumutat din inelul de buffere sau noul descriptor de primire.
- Așteptare unică de submitere: poll-ul de trezire și submiterea stocată intră în nucleu împreună prin același `submit_and_wait(1, ...)`, astfel încât runda de așteptare nu mai plătește o apelare suplimentară de sistem pentru submitere.
- Reutilizarea bufferelor de lucru: deschiderea pe cale scurtă și I/O scatter-gather de dimensiune mică partajă `ScratchPool` din driver; bufferul de cale și tabelele `iovec` se reutilizează de la o rundă la alta, iar la inactivitate recuperarea se face gradual, limitată de plafonul de reținere.
- Căutare unică a slotului: evenimentele de finalizare folosesc un singur apel `get_checked_mut` pentru a valida generația și a obține slotul simultan; finalizările deja eliberate sau expirate sunt discărate direct, fără reîntrebare în tabele.
- Destructor sincron: `LinuxFile` și `LinuxSock` partajează un singur nucleu `Rc<OwnedFd>`; operațiile în curs de rulare dețin fiecare o clonă. `Drop` eliberează în mod sigur, la nivel de anulare, pe firul apelant prin `file_drop` / `sock_drop` implicite, fără a pune task-uri în coadă.
- Recuperare condiționată la inactivitate: `has_dirty_reclaim` este setat la adevărat doar când slab-ul conține pagini recuperabile, este înregistrat un hook de recuperare sau bufferul stocat depășește plafonul de reținere; buclele de așteptare la inactivitate pot bloca la nesfârșit fără a se roti în gol.
- Slice de caracteristici ortogonale: `uring`, `poll` și `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sunt gate-uite independent la compilare; țintele non-Linux se compila ca librărie goală, asigurând că workspace-ul superior poate finaliza verificările cross-platform.
- Detecție de hardware și mediu: modulul `tune` citește `topology/core_type` și `cpu_capacity` pentru a distinge nucleele Perf/Eff (când fișierele lipsesc sau valorile sunt necunoscute, toate sunt tratate ca Perf), urmează lanțul de strămoși al `cpu.max` (sau `cpu.cfs_quota_us` de pe montura `cpu,cpuacct` în v1) al cgroup-ului v2 al procesului curent pentru a determina cota de CPU și determină modul de putere redusă din modulul de platformă ACPI sau starea bateriei; `profile_env` asamblează rezultatele în `ProfileEnv`. `probe_eff_cpu_li` furnizează lista nucleelelor eficiente energetic în aceeași rundă de detecție, `confine_eff_cpu` restricționează worker-ii blocanți la acel set, `bind_local_numa` setează `MPOL_PREFERRED` pentru nodul NUMA al primului nucleu permis; apelatorii care dețin deja topologia folosesc `bind_local_numa_node` pentru a specifica direct nodul; se returnează `false` (nu eroare) când nucleul nu suportă operația, permisiunile sunt insuficiente sau nodul este în afara limitei.
- Primitive Linux partajate: topologia, ceasurile, motorul de semnale, scanarea pe lot a directorului, derivarea proceselor, memoria partajată, monitorizarea fișierelor și TLS de nucleu sunt implementate centralizat în [hio_linux_sys](https://docs.rs/hio_linux_sys); acest crate efectuează doar legarea contractelor și re-exports.

## Poarte de funcționalități

| Nume caracteristică | Activează și | Capacitate nouă |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Caracteristici implicite | `uring`, `poll` | Ambele backend-uri selectabile |
| `uring` | Nimic | Ciclu `io_uring` de completere, opcoduri brute ale inelului `op_code` |
| `poll` | `hio_epoll` | Ciclu `epoll` de gata-șimțire |
| `net` | Nimic | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` comune ambelor backend-uri; tabel de sloturi de fișiere fixe pentru `io_uring` |
| `tcp` | `net` | `TcpDriver`; pentru `io_uring` – primire delegată în inelul de memorie tampon (inclusiv reîncărcare la `ENOBUFS`) și `SEND_ZC`; pentru `epoll` – primire/trimitere condusă de gata-șimțire |
| `ktls` | Nimic | Instalație de chei `SOL_TLS` / `TCP_ULP`; cu `tcp` activ, `LinuxSock` implementează `AsKtlsFd` |
| `udp` | `net` | `UdpDriver`, primire/trimitere pe loturi de 64 de pachete și fast-path non-blocant; pentru `io_uring` – agregare GSO/GRO suplimentară |
| `uds` | `net` | `UdsDriver`, cale `AF_UNIX` și socluri abstracte, conectare și primire/trimitere asincrone |
| `fs` | Nimic | `LinuxFile`, `FsDriver` cu citire/scriere la punct, `O_DIRECT`, `fsync`/`fdatasync`, prealocare și administrarea directorului |
| `signal` | Nimic | `SignalDriver`, `LinuxSignal`; ambele backend-uri împărtășesc procesorul `sigaction` și slotul de descriptor de trezire |
| `shm` | Nimic | `ShmDriver` și `LinuxShm` |
| `proc` | Nimic | `ProcSpawnDriver`, `proc_spawn` și `proc_kill` |
| `tty` | Nimic | `TtyDriver` și `LinuxRawGuard` |
| `watch` | Nimic | `WatchDriver`, monitorizarea directorului, așteptarea ieșirii procesului și așteptarea descriptorilor rați |

Este necesar minim `uring` sau `poll`, altfel compilarea țintei Linux eșuează. Când sunt activate simultan `fs` și `tcp`, `LinuxDriver` implementează suplimentar `SendFileDriver`: `io_uring` folosește `splice` pe piscina de țevi, `epoll` folosește `sendfile`.

## Structura fișierelor

Acest crate reține doar alegerea backend-ului și stratul de mânere portabile; implementările celor două cicluri de evenimente se află în respectivele crate de backend.

- `src/lib.rs`: organizarea modulelor, poarta de funcționalități și exportul public la rădăcina crate-ului.
- `src/tune.rs`: tip de nucleu P/E și lista nucleelelor eficiente energetic, cota CPU a cgroup-ului, starea de putere redusă și detecția legării locale NUMA.
- `src/select/mod.rs`: selecția `LinuxBackend`, detecție unică, forwardarea contractelor `LinuxDriver` / `LinuxWake` / `LinuxPlatform` și a enumerațiilor de mânere.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` comune ambelor backend-uri, precum și instalarea `AsKtlsFd` cu cheie pentru `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: forwardarea contractelor fiecărui driver către `io_uring` sau `epoll` conform backend-ului curent.
- Topologia, ceasurile, motorul de semnale, scanarea pe lot a directorului, derivarea proceselor, memoria partajată, monitorizarea fișierelor și TLS de nucleu sunt implementate în hio_linux_sys; rădăcina crate-ului re-exportă doar `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` și interfața kTLS.
- Implementarea de completere cu `io_uring` (ABI de nucleu, inel, anulare, trezire, socluri, inel de memorie tampon și primitive de fișiere) se află în [hio_uring](https://docs.rs/hio_uring).
- Implementarea de gata-șimțire cu `epoll` se află în [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrație a trezirii între fire, operației nule asincrone și returnării bufferului la expirare.

## Utilizare și interfață

Următorul exemplu complet, rularbil, corespunde `examples/wake_cancel.rs`:

```rust
//! Amestec de trezire, operație asincronă goală și returnare cu timp limitat a memoriei tampon pe un singur ciclu de evenimente Linux.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Rulare demo.
  pub fn run() -> io::Result<()> {
    // Operația goală brută și slotul cu timp limitat există doar în backend-ul de completere.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Firele de sistem obișnuite nu dețin inel, deci pot doar crește numărul de evenimente.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Operația asincronă goală se completează prin același ciclu.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timpul limitat menține memoria tampon activă; la expirare este returnată neschimbată.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Selecția backend-ului

- `LinuxBackend::Auto` detectează automat implicit: variabila de mediu `HIO_LINUX_BACKEND` are prioritate, apoi se citește `/proc/sys/kernel/io_uring_disabled`, iar în final se validează cu un `io_uring_setup` real; inelul creat cu succes este folosit direct, fără a crea un inel de detecție suplimentar.
- `HIO_LINUX_BACKEND` acceptă `auto`, `uring`, `io_uring`, `epoll` și `poll`; alte valori returnează `InvalidInput`.
- `LinuxDriver::with_backend` poate forța explicit backend-ul; solicitarea unui backend necompilat returnează `Unsupported`.
- `LinuxDriver::backend` returnează `IoUring` sau `Epoll` efectiv folosit.
- `LinuxPlatform::new_driver` este echivalent cu `LinuxDriver::new`, folosind modul automat.

### Șofer de bază și trezire între nuclee

- `LinuxPlatform` implementează `Platform`, creând prin `new_driver` un `Rc<LinuxDriver>` legat de firul curent și un `LinuxWake` transferabil între fire.
- `LinuxDriver` implementează `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) și oferă `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` precum și metode de observare a stării (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Backend-ul `epoll` nu are sloturi brute de inel; aceste metode de observare returnează zero sau `false`, iar metodele de submit returnează `Unsupported`.
- `LinuxWake` implementează `RemoteWake`; `wake` este destinat firelor obișnuite, `wake_from_core` folosește prioritar livrarea directă prin inelul de mesaje când firele apelantă deține driverul și ambele capete sunt `io_uring`, altfel revine la `eventfd`.
- `op_code` expune constantele de cod de operație `io_uring` utilizate de sondele interne.

### Detectare topologie și ceas

- `LinuxTopo` implementează `Topology`, citind CPU-urile de sistem, nodurile NUMA, grupurile de hyperthreading și restricțiile cpuset/cgroup, oferind legare de afinitate pe nucleu.
- `LinuxClock` implementează `Clock`; `mono_now_ns` returnează un timestamp monocron în nanosecunde.
- `platform::IS_NATIVE` indică dacă construcția curentă vizează platforma Linux.

### Șocete generale și tabel de fișiere fixate

Necesită activarea funcționalității `net`.

- `UnboundSock` encapsulează descriptorul de soclu de bază care nu a fost încă legat de un ciclu de evenimente concret (implementează `AsRawFd` și `AsFd`; `domain` / `sock_type` afișează familia de protocol și tipul), putând fi migrat pe nucleul țintă prin `sock_adopt`.
- `LinuxSock` este compus din variante `io_uring` sau `epoll`, oferind `raw_fd`, `domain`, `sock_type` și `detach_fd`; varianta `io_uring` are suplimentar indicele de slot de fișier fix `fixed_idx`, care la destructurarea proprietății de-anunțează automat slotul și închide descriptorul.
- `LinuxBufPool` și `LinuxManagedBuf` furnizează memorie tampon de primire gestionată pe arene de pagini; se observă `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; varianta `io_uring` are suplimentar `pbuf_active`, `enobuf_cnt` și `alloc` direct, varianta `epoll` folosește indicatori de byte din nucleu pentru închirierea la cerere.
- Ambele backend-uri ale `LinuxDriver` implementează `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, implicit `sock_drop`); observarea tabelului de fișiere fixe (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) returnează zero sub `epoll`.

### Transmitere TCP și criptare de nucleu

- După activarea funcționalității `tcp`, `LinuxDriver` implementează `TcpDriver`, acoperând `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (suportă conectare TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` și `tcp_shutdown`.
- Când `tcp` și `ktls` sunt active simultan, se exportă `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, constantele `TLS_CIPHER_*` și structurile din seria `TlsCryptoInfo`; `LinuxSock` oferă implementare `AsKtlsFd` pentru injectarea cheilor de transmitere/primire în nucleu.

### Procesare UDP prin loturi și agregare de segmente

Necesită activarea funcționalității `udp`.

- `LinuxDriver` implementează `UdpDriver`, incluzând configurare sincronă (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), transmitere/primire asincronă individuală și prin loturi (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) precum și cale rapidă nebloquantă (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limita pe lot este de 64 de datograme; limita de sarcină GSO pe pachet converge în funcție de familia de protocol la 65507 octeți pentru IPv4 / 65487 octeți pentru IPv6 nativ (`gso_max_seg` returnează 1 la eșecul sondei sau la degradare); când nucleul nu suportă `UDP_SEGMENT` sau la eroare de depășire a limitei, se divide automat sau se comută pe calea `sendmmsg` pentru transmitere.

### Șocete de domeniu Unix

Necesită activarea funcționalității `uds`.

- `LinuxDriver` implementează `UdsDriver`, oferind `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` și `uds_shutdown`, cu suport pentru șocete cu cale și spațiu de nume abstract.

### Operații pe fișiere și transmitere zero-copy

- Când este activată caracteristica `fs`, se exportă `LinuxFile` (`raw_fd` și `AsRawFd`), `LinuxDriver` implementează `FsDriver`, `Cap::direct_io` este adevărat, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sub `io_uring`, `SyncMode::Data` și `SyncMode::Barrier` folosesc `IORING_FSYNC_DATASYNC`; sub `epoll`, echivalentul este `fdatasync`; `SyncMode::Full` folosește `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, implicit `file_drop`, precum și `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Când sunt activate simultan `fs` și `tcp`, `LinuxDriver` implementează `SendFileDriver::send_file_raw`: `io_uring` cache-ază perechi de țevi per nucleu și transferă asincron intervale de fișier către soclul de flux prin `splice`; `epoll` efectuează aceeași trimitere zero-copy prin `sendfile(2)`.
- `io_uring` suportă memorie tampon fixă: `register_buf_li` înregistrează `IORING_REGISTER_BUFFERS` cu o listă `IoSliceRaw`; `file_read_fixed_at` și `file_write_fixed_at` folosesc `READ_FIXED` / `WRITE_FIXED` pe indicele de slot, eliminând costul de blocare a paginilor la fiecare transfer; `unregister_buf_li` de-anunțează, iar la destructurarea driverului se face automat de-anunțarea înainte de închiderea inelului.
- `register_buf_li` este metodă `unsafe`: în timpul înregistrării, adresa și lungimea memoriei tampon trebuie să rămână valide, nu pot fi eliberate sau realocate. Backend-ul `epoll` nu are tabel de memorie tampon fixă; înregistrarea returnează `Unsupported`, dezînregistrarea este o operație goală.

### Compilare încrucișată non-Linux

Sub ținta non-Linux nu se exportă drivere, tipuri de rețea sau fișiere; corpul crate-ului este gol, asigurând că workspace-ul superior poate finaliza compilarea și verificările cross-platform pe macOS, Windows etc.
