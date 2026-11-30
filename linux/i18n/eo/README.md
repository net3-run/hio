[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

La Linuxa malantaŭo de la hio runtime, rekte realigita per la aŭtentaj kernilaj `io_uring`-interfacoj, provizas al unu-tera ekzeca cirklo topologia detektado, miksitaj vekoj, fiksita dosieraj lokoj, TCP, kernila TLS, UDP lotara traktado kaj sekcia agregado, Unix-domenaj soĝetoj kaj dosieraj asinkronaj primumoj.

Kompletaj kernilaj petoj tenas la bufrojn kaj priskriban staton ĝis la reveno; kutimaj sistemo-fadenoj ne apartenas al iu ringo. `hio_linux` fiksas la ringa instanco, en-voja lokoj kaj bufra poolo al unu labora tero, interfadene kompartante nur la vekmanĝerilon `LinuxWake`; vekigo preferas la komunan atomaj vekflagon, sama-proceza labora tero povas rekte liveri kompletajn eventojn tra mesaĝa ringo.

## Esencaj trajtoj

- Sen enpakiga fasaĵo de kernilaj interfacoj: submetaj elementoj, kompletaj elementoj kaj komuna ringa kapo estas mapezitaj laŭbajte laŭ la kernila ABI, kontrolitaj per kompiltempaj dimensiaj kaj deklivaj asertoj, sen ekstera enpakigbiblioteko.
- Progresiva trajta konsultado: ringa inicigo reiras al `EINVAL`-flagoj laŭ la kernila versia subteno; operkodaj detektoj kaj ringa priskribo-registroj estas aktivantaj laŭ ebleco kaj reiras al la ĝenerala vojo ĉe manko.
- Miksita trans-tera vekigo: `LinuxWake` tenas la vekflagon, `eventfd`-n kaj la celan ringan priskribon; ĉe nedaŭranta celtero, neniu sistemo-voko estas lanĉita; trans-teraj laboraj teroj preferas `IORING_OP_MSG_RING`-n senmanĝeran liveradon, kutimaj fadenoj reiras al `eventfd`.
- Asinkrona nuligo kaj orfana reprenego: `OpFuture`, kiam la en-voja stato estas forlasita, transdonas la bufra posedaĵon al la loka kunteksto kaj enkrasigas asinkronan nuligon; post la kernila malfrua reveno, liberigas la bufrojn, bufra ringa pruntitan blokon aŭ novan ricevitan priskribon.
- Unuopa send-atendo: vek-sondado kaj deponitaj sendoj eniras la kernon kune en unu `submit_and_wait(1, ...)`; atendaj rondoj ne plu pagas kroman sistemvokon pro la sendado.
- Reuzo de provizoraj bufroj: malfermo per mallongaj vojoj kaj malgrandaj disĵet-kolektaj operacioj kune uzas la `ScratchPool` en la pelilo; vojbufroj kaj `iovec`-tabeloj estas reuzataj inter rondoj, kaj dum senokupo la rekuperado estas moderigata laŭ la retena supra limo.
- Unuopa fakoserĉado: kompletigaj eventoj per unu `get_checked_mut` samtempe kontrolas la generacion kaj akiras la fakon; jam liberigitaj aŭ kadukaj kompletigoj estas rekte forĵetataj, sen ripeta tabeloserĉado.
- Sinkrona detruo: `LinuxFile` kaj `LinuxSock` kunhavas unukernan `Rc<OwnedFd>`, kaj survojaj operacioj ĉiu tenas klonon; `Drop` per la defaŭltaj `file_drop` / `sock_drop` liberigas nuligsekure en la vokanta fadeno, sen enviciigi taskojn.
- Kondiĉa senokupa rekuperado: `has_dirty_reclaim` veriĝas nur kiam aperas rekupereblaj paĝoj en slab, rekupera hoko estas registrita, aŭ la provizora bufro superas la retenan supran limon; la senokupa ciklo tial povas bloki senlime sen vana turniĝado.
- Orthogonaj trajtaj tranĉoj: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` estas ĉiu independe pordkomilataj; ne-Linuxaj celoj eblas normala komilo, nur eksportante `LinuxError`.

## Trajta pordo

| Trajta nomo             | Komuna aktivo                   | Novaj kapabloj                                                                                                                 |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Defaŭta malplena trajto | Nenio                           | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                           |
| `net`                   | Nenio                           | Malplena fiksita dosieraj loka tablo, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                            |
| `tcp`                   | `net`                           | `TcpDriver`-implemento, bufra ringa prizorgata pakad-ricevo (inkl. `ENOBUFS` repletegon) kaj `SEND_ZC` nul-kopia skriba rifo   |
| `ktls`                  | Nenio (postulas samtempe `tcp`) | `SOL_TLS` / `TCP_ULP`-ŝlosila instalado kaj `AsKtlsFd`                                                                         |
| `udp`                   | `net`                           | `UdpDriver`-implemento, 64-paka lotara sendo-ricevo, GSO/GRO sekcia agregado kaj neblova forta rapidvojo                       |
| `uds`                   | `net`                           | `UdsDriver`-implemento, `AF_UNIX`-voja kaj abstraktaj soĝetoj asinkrona konekto-sendo-ricevo                                   |
| `fs`                    | Nenio                           | `LinuxFile`, `FsDriver` fiksita-punkta lego-skribo, `O_DIRECT`, `fsync`/`fdatasync`, anticipe aloko kaj dosieruma administrado |

Kiam `fs` kaj `tcp` estas samtempe aktivitaj, `LinuxDriver` aldone realigas `SendFileDriver`, uzante kanalan poolon per `splice` por kompleti nul-kopian transiron de dosiero al soĝeto.

## Dosiera dispoziĝo

- `src/lib.rs`: modula organizo, trajta pordo kaj kruta radika publika eksporto.
- `src/error.rs`: `LinuxError` kaj konvertado al `io::Error`.
- `src/topo.rs`: `LinuxTopo` topologia analizo (sekvante cgroup/cpuset kotojn) kaj `LinuxClock`.
- `src/uring/abi.rs`: `io_uring`-aj kernilaj strukturoj, konstantoj, `op_code` kaj sistemo-voka enpakigo.
- `src/uring/ring.rs`: ringa memora mapado, submetaj kaj kompletaj kursoraj antaŭenigoj.
- `src/uring/mod.rs`: `LinuxPlatform` kaj `LinuxDriver` eventa cirkla implemento.
- `src/wake.rs`: atoma vekflago, `eventfd` kaj mesaĝaringa vekigo realiganta `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` nulig-repreniga ŝtatmaŝino kaj tempolimitaj primumoj.
- `src/net.rs`: malplenaj fiksita dosieraj lokoj, `LinuxSock`, `UnboundSock`, `LinuxBufPool` kaj `NetDriver`.
- `src/bufring.rs`: kernila registita bufra ringo `PbufRing` kaj loka reprenego.
- `src/tcp.rs`: `TcpDriver`, vektoraj sendo-ricevo kaj `MSG_FASTOPEN`-konekto.
- `src/tcp_zc.rs`: prizorgata pakad-ricevo, bufra ringa `ENOBUFS` memsanigo kaj `SEND_ZC` nul-kopia sendado.
- `src/ktls.rs`: `SOL_TLS`-ŝlosilaj strukturoj kaj `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO kontrolmesaĝaj kodego-dekodego kaj nehavebla-kernila aŭtomata rifo.
- `src/uds.rs`: `UdsDriver` kaj orfanaj konektoj ricevpriskriba reprenego.
- `src/fs.rs`: `LinuxFile` kaj `FsDriver` plena asinkrona dosiera, dosieruma kaj samigaj primumoj.
- `src/splice.rs`: kanala poola administrado kaj `SendFileDriver`.
- `examples/wake_cancel.rs`: transfadena vekigo, asinkrona nulo-operacio kaj tempolimita bufro-remetema demonstrado.

## Uzado kaj interfacoj

La jena kompleta ege ekzemplebla ekzemplo kongruas al `examples/wake_cancel.rs`:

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

### Baza ŝofilo kaj trans-tera vekigo

- `LinuxPlatform` realigas `Platform`, per `new_driver` krei al la nuna fadeno ligitan `Rc<LinuxDriver>`-n kaj tra-fadene transdonabile `LinuxWake`-n.
- `LinuxDriver` realigas `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), kaj provizas `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` kaj statobservadajn metodojn (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` realigas `RemoteWake`; `wake` servas kutimajn fadenojn, `wake_from_core` preferas mesaĝaringan rekta liveradon kiam la vokanta fadeno tenas la ŝofilon.
- `op_code` ekspozas la `io_uring` operkodajn konstantojn uzitajn de internaj detektiloj.

### Topologia detektado kaj horo

- `LinuxTopo` realigas `Topology`, legas sisteman CPU-n, NUMA-nodojn, supertonajn grupojn kaj cpuset/cgroup limojn, kaj provizas teran afinecon-ligadon.
- `LinuxClock` realigas `Clock`; `mono_now_ns` revenas la monotone nanosekundan tempomarkon.
- `platform::IS_NATIVE` indikas ĉu la nuna konstruo celas la Linuxan platformon.

### Ĝenerala soĝeto kaj fiksita dosiertablo

Postulas aktivigo de la `net`-trajto.

- `UnboundSock` enpakigas la suban soĝeta priskribon ne ligitan al specifa `io_uring`-ringo (realigas `AsRawFd` kaj `AsFd`; `domain` / `sock_type` montras la protokolan familion kaj tipon), kaj povas migradi al la celtero per `sock_adopt`.
- `LinuxSock` aldonas opcion fiksita dosiera loka indekso (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), aŭtomate nuligas la lokon kaj fermas la priskribon dum la posedaĵa disfalo.
- `LinuxBufPool` kaj `LinuxManagedBuf` provizas paĝa-arena administritajn ricevbufrojn; subtenas kernilan bufra ringa registron (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` realigas `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, la defaŭltan `sock_drop`), kaj provizas interfacon por observado de la fiksita dosiertabelo kaj sondado (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP-transporto kaj kernila ĉifrado

- Post aktivigo de la `tcp`-trajto, `LinuxDriver` realigas `TcpDriver`, kovrante `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (subtenante TFO-konekton), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` kaj `tcp_shutdown`.
- Kiam `tcp` kaj `ktls` estas samtempe aktivitaj, eksportas `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`-konstantojn kaj `TlsCryptoInfo`-seriojn; `LinuxSock` provizas uzeblan `AsKtlsFd`-realon por enmeti send-ricev ŝlosilojn al la kernilo.

### UDP lotara traktado kaj sekcia agregado

Postulas aktivigo de la `udp`-trajto.

- `LinuxDriver` realigas `UdpDriver`, enhavante sinkronajn agordojn (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkronajn ŝupakajn kaj lotajn sendo-ricevojn (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) kaj neblova rapidvojojn (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- La maksimuma lota limo estas 64 datogramoj; la GSO ŝupaka ŝarga limo konverĝas laŭ protokola familio al IPv4 65507 bajtoj / nativa IPv6 65487 bajtoj (`gso_max_seg` detektileco aŭ malaltigo revenas 1); kiam la kernilo ne subtenas `UDP_SEGMENT` aŭ superliman eraron, aŭtomate dividas aŭ ŝanĝas al `sendmmsg`-vojo por sendi.

### Unix-domenaj soĝetoj

Postulas aktivigo de la `uds`-trajto.

- `LinuxDriver` realigas `UdsDriver`, provizante `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` kaj `uds_shutdown`, subtenante vojaĵajn kaj abstraktajn nomspacajn soĝetojn.

### Dosieraj operacioj kaj nul-kopia sendado

- Post ŝalto de la trajto `fs`, `LinuxFile` estas eksportata (`raw_fd` kaj `AsRawFd`), `LinuxDriver` realigas `FsDriver` kaj provizas detekton per `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` kaj `SyncMode::Barrier` uzas `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, la defaŭltan `file_drop`, kaj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kiam `fs` kaj `tcp` estas samtempe aktivitaj, `LinuxDriver` realigas `SendFileDriver::send_file_raw`, keshas en-terajn parencajn kanalojn kaj per `splice` asinkrone transportas dosierajn regionojn al flua soĝeto.

### Ne-Linuxa kruc-konstruo

Sub ne-Linuxaj celoj, ŝofiloj, retaj kaj dosieraj tipoj ne estas eksportitaj; nur `LinuxError` kaj `From<LinuxError> for io::Error` estas konservitaj, garantante ke la supra laborspaco povas plenumi transplatforman kompilon kaj kontrolon sub macOS, Windows kaj aliaj medioj.
