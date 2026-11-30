[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Cúlaobh Linux d'am reatha hio, curtha i bhfeidhm go díreach ar bhunchomhéadan eithne `io_uring`, a sholáthraíonn braiteolaíocht tóipeolaíochta, múscailt hibrideach, sliotáin chomhad sheasta, TCP, TLS eithne, baiscphróiseáil agus comhiomlánú deighleog UDP, sóicéid fearainn Unix agus primitíbh comhad neamhshioncronacha don lúb fhorghníomhaithe aonchroí.

Coinníonn iarratais eithne atá bunaithe ar chríochnú maoláin agus staid tuairiscithe go dtí go bhfilleann siad, agus ní bhaineann gnáthshnáithe córais le haon fháinne. Socraíonn `hio_linux` ásc fháinne, na sliotáin atá idir lámha agus an linn mhaolán ar aon eithne oibre amháin; ní roinntear thar shnáithe ach an láimhseálaí múscailte `LinuxWake`; téann an mhúscailt ar dtús trí chomhartha dúisithe adamhaigh roinnte, agus is féidir le heithní oibre sa phróiseas céanna imeachtaí críochnaithe a sheachadadh go díreach tríd an bhfáinne teachtaireachta.

## Príomhghnéithe

- Comhéadan eithne gan fhilleadh: mapáiltear míreanna submission queue, míreanna completion queue agus ceanntáisc fáinne roinnte beart ar bheart de réir ABI na heithne, agus deimhnítear le dearbhuithe méide agus fritháirimh ag am tiomsúcháin iad, gan dul trí leabharlann fhillte thríú páirtí.
- Comhchainteanna gnéithe céimseanacha: filltear ar bhratacha `EINVAL` le linn túsú fáinne de réir a mhéid a thacaíonn an eithne leo; iarrtar cuardach cóid oibríochta agus clárú tuairisceoirí fáinne a chumasú chomh mór agus is féidir, agus filltear ar chonair ghinearálta nuair nach mbíonn siad ar fáil.
- Múscailt hibrideach thraschroí: coinníonn `LinuxWake` comhartha dúisithe, `eventfd` agus tuairisceoir an fháinne sprice; ní spreagtar aon ghlao córais nuair nach bhfuil an eithne sprice ina codladh; idir eithní oibre téitear ar dtús trí sheachadadh náid-láimhseálaí le `IORING_OP_MSG_RING`, agus filleann gnáthshnáithe ar `eventfd`.
- Cealú neamhshioncronach agus aisghabháil dílleachtaí: nuair a chaitear an staid idir lámha de `OpFuture`, aistrítear úinéireacht maoláin chuig comhthéacs an tsliotáin agus scuatar cealú neamhshioncronach; tar éis filleadh moillithe ón eithne, scaoiltear an maolán, bloc a fuarthas ar iasacht ón bhfáinne mhaolán nó tuairisceoir nua-glactha.
- Feithimh aonseachbhailíochta: téann pollú deighilte agus seachbhailíochtaí sealadacha isteach sa ghnéas tríd an `submit_and_wait(1, ...)` céanna, ní págann an turas feithimh glaoch córas eile ar son seachbhailíochta.
- Athúsáid bhuaile sealadach: roinneann oscailtí bealaí gairid agus díscriogáil-ghabháil bheag an `ScratchPool` laistigh den tiomóir; athúsáitear buaile bealaí agus táblaí `iovec` de réir thuras, agus déanann an athbhreithniú saor a mhúnlaíocht de réir na gceartanna coimeáda.
- Aonlorgáil slóite: úsáideann tachairtí déanta aon `get_checked_mut` chun gléas a fhíordhéanamh agus slot a fháil ag an am céanna; scaoiltear déantaí slánaithe nó trécha go díreach, gan an tábla a chuardach arís.
- Díchomhaireamh comhshamhaithe: roinneann `LinuxFile` agus `LinuxSock` aon `Rc<OwnedFd>` aonghnéasach, coinníonn gach oibríocht sa sruth a clón; scríobhann `Drop` trí `file_drop` / `sock_drop` réamhshocaithe go sábháilte sa hennéad glaoigh, gan tasc a chur i gceann.
- Athbhreithniú saor coinníollach: déantar `has_dirty_reclaim` fíor amháin nuair atá leathanach athbhreithnitheach ag an slab, nuair atá rábaí athbhreithnithe arna clárú, nó nuair a sháraíonn an buaile staitseach na gceartanna coimeáda; mar sin is féidir leis an imlhá saor blocáil go héigeanta gan cuairt.
- Slisní gnéithe ortagánacha: tiomsaítear `net`, `tcp`, `udp`, `uds`, `fs` agus `ktls` go neamhspleách faoi gheataí; is féidir spriocanna neamh-Linux a thiomsú go hiondúil fós, agus ní onnmhairítear ach `LinuxError`.

## Geataí Gnéithe

| Ainm na Gné                 | A osclaítear in éineacht                           | Cumas breise                                                                                                                                                                |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Gné réamhshocraithe fholamh | Ceann ar bith                                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                                        |
| `net`                       | Ceann ar bith                                      | Tábla scáinte de shliotáin chomhad sheasta, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                                   |
| `tcp`                       | `net`                                              | Cur i bhfeidhm `TcpDriver`, glacadh pacáistí faoi bhainistíocht an fháinne mhaoláin (lena n-áirítear athlíonadh `ENOBUFS`) agus filleadh ar scríobh gan chóipeáil `SEND_ZC` |
| `ktls`                      | Ceann ar bith (ní mór `tcp` a oscailt in éineacht) | Suiteáil eochracha `SOL_TLS` / `TCP_ULP` agus `AsKtlsFd`                                                                                                                    |
| `udp`                       | `net`                                              | Cur i bhfeidhm `UdpDriver`, seoladh/glacadh baisc de 64 phacáid, comhiomlánú deighleog GSO/GRO agus cosán tapa pléasctha neamhbhacach                                       |
| `uds`                       | `net`                                              | Cur i bhfeidhm `UdsDriver`, nascadh agus seoladh/glacadh neamhshioncronach trí shóicéid chonair agus theibí `AF_UNIX`                                                       |
| `fs`                        | Ceann ar bith                                      | `LinuxFile`, léamh/scríobh ag pointe sonraithe le `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, réamh-leithdháileadh agus bainistíocht eolaire                               |

Nuair a osclaítear `fs` agus `tcp` le chéile, cuireann `LinuxDriver` `SendFileDriver` i bhfeidhm chomh maith, agus déanann sé aistriú gan chóipeáil ó chomhad go sóicéad trí `splice` le cabhair ó linn píopaí.

## Leagan Amach na gComhad

- `src/lib.rs`: eagrú modúl, geataíocht ghnéithe agus onnmhairí poiblí fhréamh an chráta.
- `src/error.rs`: `LinuxError` agus an tiontú go `io::Error`.
- `src/topo.rs`: parsáil thóipeolaíochta `LinuxTopo` (a chloíonn le cuótaí cgroup/cpuset) agus `LinuxClock`.
- `src/uring/abi.rs`: struchtúir eithne `io_uring`, tairisigh, `op_code` agus fillteáin ghlao córais.
- `src/uring/ring.rs`: mapáil chuimhne fáinne, cur chun cinn cúrsóirí seolta agus críochnaithe.
- `src/uring/mod.rs`: cur i bhfeidhm lúb imeachtaí `LinuxPlatform` agus `LinuxDriver`.
- `src/wake.rs`: comhartha dúisithe adamhach, `eventfd` agus múscailt fáinne teachtaireachta a chuireann `LinuxWake` i bhfeidhm.
- `src/cancel.rs`: meaisín staide aisghabhála cealaithe `UringOp`, `OpFuture` agus primitíbh teorann ama.
- `src/net.rs`: sliotáin scáinte comhad sheasta, `LinuxSock`, `UnboundSock`, `LinuxBufPool` agus `NetDriver`.
- `src/bufring.rs`: fáinne maolán cláraithe san eithne `PbufRing` agus aisghabháil sliotán.
- `src/tcp.rs`: `TcpDriver`, seoladh/glacadh veicteora agus nascadh `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: glacadh pacáistí faoi bhainistíocht, féinleigheas `ENOBUFS` ar an bhfáinne mhaolán agus seoladh gan chóipeáil `SEND_ZC`.
- `src/ktls.rs`: struchtúr eochair `SOL_TLS` agus `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, ionchódú/díchódú teachtaireachtaí rialaithe GSO/GRO agus filleadh uathoibríoch nuair nach dtacaíonn an eithne.
- `src/uds.rs`: `UdsDriver` agus aisghabháil tuairisceoirí glactha do naisc dhílleachta.
- `src/fs.rs`: `LinuxFile` agus an tsraith iomlán de primitíbh neamhshioncronacha comhad, eolaire agus sioncronaithe de chuid `FsDriver`.
- `src/splice.rs`: bainistíocht linne de phíopaí agus `SendFileDriver`.
- `examples/wake_cancel.rs`: taispeántas ar mhúscailt thras-snáithe, ar oibríocht neamhní neamhshioncronach agus ar fhilleadh maoláin faoi theorainn ama.

## Úsáid agus Comhéadan

Freagraíonn an sampla iomlán inseolta seo a leanas do `examples/wake_cancel.rs`:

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

### Tiománaí Bunúsach agus Múscailt Thraschroí

- Cuireann `LinuxPlatform` `Platform` i bhfeidhm, agus trí `new_driver` cruthaíonn sé `Rc<LinuxDriver>` atá ceangailte leis an snáithe reatha agus `LinuxWake` is féidir a aistriú thar shnáithe.
- Soláthraíonn `LinuxDriver` an `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), in aghaidh `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` agus modhanna breathnaithe stáit (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- Cuireann `LinuxWake` `RemoteWake` i bhfeidhm; úsáideann gnáthshnáithe `wake`, agus téann `wake_from_core` ar dtús trí sheachadadh díreach ar an bhfáinne teachtaireachta nuair a choinníonn an snáithe glaoithe an tiománaí.
- Nochtaíonn `op_code` tairisigh chóid oibríochta `io_uring` a úsáideann na próbanna inmheánacha.

### Braiteolaíocht Tóipeolaíochta agus Clog

- Cuireann `LinuxTopo` `Topology` i bhfeidhm; léann sé CPU an chórais, nóid NUMA, grúpaí hipear-snáithe agus srianta cpuset/cgroup, agus soláthraíonn sé ceangal cleamhnais le heithní.
- Cuireann `LinuxClock` `Clock` i bhfeidhm; filleann `mono_now_ns` stampa ama nanaosecondach monataonach.
- Léiríonn `platform::IS_NATIVE` an bhfuil an tógáil reatha dírithe ar ardán Linux.

### Sóicéid Ghinearálta agus Tábla Comhad Seasta

Ní mór an ghné `net` a oscailt.

- Fillann `UnboundSock` tuairisceoir sóicéid bhunúsach nach bhfuil ceangailte le fáinne `io_uring` ar leith (cuireann sé `AsRawFd` agus `AsFd` i bhfeidhm; féachann `domain` / `sock_type` ar an teaghlach prótacail agus ar an gcineál), agus is féidir é a aistriú chuig an eithne sprice trí `sock_adopt`.
- Tá innéacs sliotáin chomhad sheasta roghnach ceangailte le `LinuxSock` (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); díchláraíonn sé an sliotán go huathoibríoch agus dúnann an tuairisceoir nuair a scriostar a úinéireacht.
- Soláthraíonn `LinuxBufPool` agus `LinuxManagedBuf` maoláin ghlactha atá á mbainistíocht mar airéanaí de réir leathanach; tacaíonn siad le clárú fáinne maolán eithne (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- Soláthraíonn `LinuxDriver` an `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` réamhshocaithe), in aghaidh aindéachtaí breathnaithe agus pollú ar thábla comhaid rialaithe (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Iompar TCP agus Criptiú Eithne

- Tar éis an ghné `tcp` a oscailt, cuireann `LinuxDriver` `TcpDriver` i bhfeidhm, lena n-áirítear `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (a thacaíonn le nascadh TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`.
- Nuair a osclaítear `tcp` agus `ktls` le chéile, onnmhairítear na tairisigh `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` agus struchtúir na sraithe `TlsCryptoInfo`; soláthraíonn `LinuxSock` cur i bhfeidhm `AsKtlsFd` chun eochracha seolta agus glactha a instealladh san eithne.

### Baiscphróiseáil UDP agus Comhiomlánú Deighleog

Ní mór an ghné `udp` a oscailt.

- Cuireann `LinuxDriver` `UdpDriver` i bhfeidhm, lena n-áirítear cumraíocht shioncronach (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), glacadh agus seoladh neamhshioncronach aonphacáide agus baiscphacáide (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) agus cosáin tapa neamhbhacacha (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Is é 64 datagram uaslíon aon bhaisc amháin; déantar uaslíon ualaigh aonphacáide GSO a theorannú de réir an teaghlaigh phrótacail go 65507 beart d'IPv4 / 65487 beart d'IPv6 dúchasach (filleann `gso_max_seg` ar 1 má theipeann an próba nó tar éis díghrádaithe); nuair nach dtacaíonn an eithne le `UDP_SEGMENT` nó nuair a thuairiscítear earráid thar theorainn, roinntear go huathoibríoch é nó aistrítear chuig an gcosán seolta `sendmmsg`.

### Sóicéid Fearainn Unix

Ní mór an ghné `uds` a oscailt.

- Cuireann `LinuxDriver` `UdsDriver` i bhfeidhm, agus soláthraíonn sé `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`; tacaíonn sé le sóicéid chonair agus le sóicéid ainmspáis theibí.

### Oibríochtaí Comhad agus Seoladh Gan Chóipeáil

- Nuair a chuirtear an ghné `fs` ar feidhm, seolann `LinuxFile` (`raw_fd` agus `AsRawFd`); soláthraíonn `LinuxDriver` an `FsDriver`, in aghaidh próiseáil `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (téann `SyncMode::Data` agus `SyncMode::Barrier` tríd `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` réamhshocaithe, in aghaidh `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Nuair a osclaítear `fs` agus `tcp` le chéile, cuireann `LinuxDriver` `SendFileDriver::send_file_raw` i bhfeidhm; cuireann sé píopaí péireáilte san eithne i dtaisce agus aistríonn sé go neamhshioncronach raonta comhad chuig sóicéid sruthacha trí `splice`.

### Tras-thógáil Neamh-Linux

Faoi spriocanna neamh-Linux, ní onnmhairítear cineálacha tiomána, líonra ná comhad; ní choinnítear ach `LinuxError` agus `From<LinuxError> for io::Error`, rud a chinntíonn gur féidir le spás oibre na sraithe uachtaraí tiomsú agus seiceáil trasardáin a dhéanamh i macOS, Windows agus i dtimpeallachtaí den chineál sin.
