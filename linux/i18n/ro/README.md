[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend Linux pentru runtime-ul hio, implementat direct pe interfața raw de nucleu `io_uring`, oferind buclei de execuție pe un singur nucleu: detectarea topologiei, trezirea hibridă, sloturile de fișier fixate, TCP, TLS de nucleu, procesare UDP prin loturi și agregare de segmente, șocete de domeniu Unix și primitive asincrone de fișier.

Cererile de nucleu de tip completare rețin bufferurile și starea descriptorilor până la returnare, iar firele de sistem obișnuite nu aparțin niciunui inel. `hio_linux` fixează instanțele de inel, sloturile în curs și piscina de buffere pe un singur nucleu de lucru, partajând între fire doar manerul de trezire `LinuxWake`; trezirea preferă fanionul atomic partajat, iar nucleele de lucru din același proces pot livra direct evenimente de completare prin inelul de mesaje.

## Funcționalități cheie

- Interfață de nucleu fără încapsulare: intrările cozii de submitere, intrările cozii de completare și anteturile partajate ale inelului sunt mappate byte cu byte conform ABI-ului de nucleu, validate prin aserțiuni de dimensiune și deplasare la nivel de compilare, fără bibliotecă de încapsulare terță parte.
- Negociere progresivă a funcțiilor: inițializarea inelului retrage fanioanele `EINVAL` în funcție de nivelul de suport al versiunii de nucleu; sondarea codurilor de operație și înregistrarea descriptorilor de inel se activează la cel mai bun efort, cu retragere pe calea generică când nu sunt disponibile.
- Trezire hibridă între nuclee: `LinuxWake` deține fanionul de trezire, `eventfd` și descriptorul inelului țintă; când nucleul țintă nu doarme, nu se declanșează apel de sistem; între nucleele de lucru se preferă livrarea fără maner prin `IORING_OP_MSG_RING`, iar firele obișnuite se retrag pe `eventfd`.
- Anulare asincronă și reclaim al orfanilor: `OpFuture`, când starea în curs este abandonată, transferă proprietatea bufferului către contextul slotului și înșirează anularea asincronă; după întoarcerea întârziată a nucleului, eliberează bufferul, blocul împrumutat din inelul de buffere sau noul descriptor de primire.
- Așteptare unică de submitere: poll-ul de trezire și submiterea stocată intră în nucleu împreună prin același `submit_and_wait(1, ...)`, astfel încât runda de așteptare nu mai plătește o apelare suplimentară de sistem pentru submitere.
- Reutilizarea bufferelor de lucru: deschiderea pe cale scurtă și I/O scatter-gather de dimensiune mică partajă `ScratchPool` din driver; bufferul de cale și tabelele `iovec` se reutilizează de la o rundă la alta, iar la inactivitate recuperarea se face gradual, limitată de plafonul de reținere.
- Căutare unică a slotului: evenimentele de finalizare folosesc un singur apel `get_checked_mut` pentru a valida generația și a obține slotul simultan; finalizările deja eliberate sau expirate sunt discărate direct, fără reîntrebare în tabele.
- Destructor sincron: `LinuxFile` și `LinuxSock` partajează un singur nucleu `Rc<OwnedFd>`; operațiile în curs de rulare dețin fiecare o clonă. `Drop` eliberează în mod sigur, la nivel de anulare, pe firul apelant prin `file_drop` / `sock_drop` implicite, fără a pune task-uri în coadă.
- Recuperare condiționată la inactivitate: `has_dirty_reclaim` este setat la adevărat doar când slab-ul conține pagini recuperabile, este înregistrat un hook de recuperare sau bufferul stocat depășește plafonul de reținere; buclele de așteptare la inactivitate pot bloca la nesfârșit fără a se roti în gol.
- Slice ortogonale de funcții: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` sunt compilate cu poarte independente; țintele non-Linux se compilează în continuare normal, exportând doar `LinuxError`.

## Poarte de funcționalități

| Funcționalitate                 | Activează și                | Capacități noi                                                                                                                                           |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Funcționalitate implicită goală | Niciuna                     | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                     |
| `net`                           | Niciuna                     | Tabel rare de sloturi de fișier fixate, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                    |
| `tcp`                           | `net`                       | Implementare `TcpDriver`, primire pachete gestionată prin inel de buffere (inclusiv reîmbutire la `ENOBUFS`) și retragere la scriere zero-copy `SEND_ZC` |
| `ktls`                          | Niciuna (necesită și `tcp`) | Instalare chei `SOL_TLS` / `TCP_ULP` și `AsKtlsFd`                                                                                                       |
| `udp`                           | `net`                       | Implementare `UdpDriver`, transmitere/primire prin loturi de 64 de pachete, agregare de segmente GSO/GRO și cale rapidă nebloquantă pentru rafale        |
| `uds`                           | `net`                       | Implementare `UdsDriver`, conectare și transmitere/primire asincrone pentru șocete `AF_UNIX` cu cale și spațiu abstract                                  |
| `fs`                            | Niciuna                     | `LinuxFile`, citire/scriere la offset prin `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, prealocare și management de directoare                           |

Când `fs` și `tcp` sunt active simultan, `LinuxDriver` implementează suplimentar `SendFileDriver`, realizând transfer zero-copy de la fișier la șocet prin `splice` cu ajutorul unei piscine de conducte.

## Structura fișierelor

- `src/lib.rs`: organizarea modulelor, poarta de funcționalități și exportul public la rădăcina crate-ului.
- `src/error.rs`: `LinuxError` și conversia către `io::Error`.
- `src/topo.rs`: analiza topologiei `LinuxTopo` (respectând cotele cgroup/cpuset) și `LinuxClock`.
- `src/uring/abi.rs`: structurile de nucleu `io_uring`, constante, `op_code` și încapsularea apelurilor de sistem.
- `src/uring/ring.rs`: maparea memoriei inelului și avansarea cursorului de submitere și a cursorului de completare.
- `src/uring/mod.rs`: implementarea buclei de evenimente pentru `LinuxPlatform` și `LinuxDriver`.
- `src/wake.rs`: implementarea trezirii prin fanion atomic, `eventfd` și inel de mesaje – `LinuxWake`.
- `src/cancel.rs`: mașina de stări pentru anulare și reclaim `UringOp`/`OpFuture` și primitive de expirare.
- `src/net.rs`: sloturi rare de fișier fixate, `LinuxSock`, `UnboundSock`, `LinuxBufPool` și `NetDriver`.
- `src/bufring.rs`: inelul de buffere înregistrat în nucleu `PbufRing` și reclaim-ul sloturilor.
- `src/tcp.rs`: `TcpDriver`, transmitere/primire vectorială și conectare `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: primire pachete gestionată, auto-reparare la `ENOBUFS` în inelul de buffere și transmitere zero-copy `SEND_ZC`.
- `src/ktls.rs`: structuri de chei `SOL_TLS` și `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, codificare/decodificare mesaje de control GSO/GRO și retragere automată pentru nuclee nesuportate.
- `src/uds.rs`: `UdsDriver` și reclaim-ul descriptorilor de primire pentru conexiuni orfane.
- `src/fs.rs`: `LinuxFile` și suitea completă de primitive asincrone de fișier, director și sincronizare prin `FsDriver`.
- `src/splice.rs`: management prin piscină de conducte și `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrație a trezirii între fire, operației nule asincrone și returnării bufferului la expirare.

## Utilizare și interfață

Următorul exemplu complet, rularbil, corespunde `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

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

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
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

### Șofer de bază și trezire între nuclee

- `LinuxPlatform` implementează `Platform`, creând prin `new_driver` un `Rc<LinuxDriver>` legat de firul curent și un `LinuxWake` transferabil între fire.
- `LinuxDriver` implementează `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) și oferă `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` precum și metode de observare a stării (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementează `RemoteWake`; `wake` este destinat firelor obișnuite, iar `wake_from_core` preferă livrarea directă prin inelul de mesaje când firul apelant deține șoferul.
- `op_code` expune constantele de cod de operație `io_uring` utilizate de sondele interne.

### Detectare topologie și ceas

- `LinuxTopo` implementează `Topology`, citind CPU-urile de sistem, nodurile NUMA, grupurile de hyperthreading și restricțiile cpuset/cgroup, oferind legare de afinitate pe nucleu.
- `LinuxClock` implementează `Clock`; `mono_now_ns` returnează un timestamp monocron în nanosecunde.
- `platform::IS_NATIVE` indică dacă construcția curentă vizează platforma Linux.

### Șocete generale și tabel de fișiere fixate

Necesită activarea funcționalității `net`.

- `UnboundSock` encapsulează descriptorul de șocet de bază nu legat de un anumit inel `io_uring` (implementează `AsRawFd` și `AsFd`; `domain` / `sock_type` pentru consultarea familiei de protocol și a tipului), putând fi migrat pe nucleul țintă prin `sock_adopt`.
- `LinuxSock` are un index opțional de slot de fișier fixat (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); la distrugerea proprietății, slotul se dezabonează automat și descriptorul se închide.
- `LinuxBufPool` și `LinuxManagedBuf` oferă buffere de primire gestionate pe arena de pagini; suportă înregistrarea inelului de buffere al nucleului (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementează `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` implicit) și oferă interfața de observare a tabelei fixe de fișiere și de poll (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Cuprinzând feature `fs` activat, se exportă `LinuxFile` (`raw_fd` și `AsRawFd`), `LinuxDriver` implementează `FsDriver` și oferă detectarea `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` și `SyncMode::Barrier` merg prin `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` implicit, precum și `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Când `fs` și `tcp` sunt active simultan, `LinuxDriver` implementează `SendFileDriver::send_file_raw`, menține în cache perechi de conducte pe nucleu și mută asincron intervalul de fișier către șocetul de flux prin `splice`.

### Compilare încrucișată non-Linux

Pe ținte non-Linux nu se exportă tipurile de șofer, rețea și fișier; se păstrează doar `LinuxError` și `From<LinuxError> for io::Error`, garantând că spațiul de lucru superior poate finaliza compilarea și verificarea multiplatformă în medii macOS, Windows etc.
