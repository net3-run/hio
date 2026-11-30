# hio_linux

Cúl-bhealach Linux don réamhrith hio, a sholáthraíonn ciorcal tionscnacha comhlánaithe `io_uring` agus ciorcal tionscnacha réidh `epoll`, agus a chuireann ar fáil don chlár aon-chruacha: tásáil toipeolaíochta, tógáil tras-hreath, suíomh comhaid shéinge, TCP, TLS croíleata, próiseáil bheartaíochta agus cuimsiú gearrthe UDP, sioscaigh réimimh Unix, agus bunphrionsail asioncronacha comhaid.

Roghnaíonn foilseachán amháin an cúl-bhealach go huathoibríoch de réir timpeallachta rith: téann croíleata nua ar `io_uring`, agus téann croíleata seana nó comhchur srianta ar ais chuig `epoll`. Roinneann an dá chiorcal an dáimh chéanna cineálacha poiblí, agus is comhdaithreach cúl-bhalaigh ag am compháirthe iad `LinuxDriver` agus gach lámhshlabhra, mar sin ní gá don sraith comhaid an cur i bhfeidhm fíor a aithint.

Coinníonn iarrataí croíleata comhlánaithe na buafair agus stádas an tsonraigh go dtí go nfilltear iad ar ais, agus níl aon chlach ar an gcórais ghnátha ceangailte le cláire ar bith. Cuirtear sampla an chliain, na suíomhanna ar siúl, agus an pool buafair ar chruach oibre amháin ag `hio_linux`, agus roinnear lámhshlabhra tógála `LinuxWake` tras-hreath amháin; tugtar tairbhe don mhrat comhairim chandamach comhroinnte ar dtús, agus is féidir le cruach oibre sa chéim chéanna tionscnacha comhlánaithe a sheoladh go díreach tríd an gcláire mianach.

## Príomhghnéithe

- Oiriúnú uathoibríoch don dá chúl-bhealach: aithníonn `LinuxBackend` an mód uathoibríoch, `io_uring` fhorzaithe, agus `epoll` fhorzaithe; sa mhód uathoibríoch, stóráiltear tairseach na tásála i gcaibhniúin trí-ghléisiúil ar leibhéal an phróisis (annam, in úsáid, neamh-in úsáid). Nuair atá sé in-annam, déantar tairseach ar `io_uring_disabled` ar dtús ansin cláire fíor a thógáil; má thagann sé de ghaí, sonraítear mar in úsáid, má dhíochloítear, sonraítear mar neamh-in úsáid; nuair atá sé in úsáid, tógtar an chláire díreach, agus má dhéantar é a dhíchumasú rithimh, athraítear go neamh-in úsáid; nuair atá sé neamh-in úsáid, téar go díreach chuig `epoll`. Ní dhíolaineacht ghearr-áras ach amháin a bhaineann le casadh, ní athraíonn sí an chaibhniún.
- Casadh ar theip: nuair a fhilleann `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` nó `EINVAL`, sonraítear é mar neamh-in úsáid go buan agus déantar aistriú chuig `epoll`; ní dhéantar tásáil ar chórais ina bhfuil `io_uring_disabled=2`. Tugtar earráidí eile, seachas díolaineacht ghearr-áras, aníos mar atá siad gan caibhniú.
- Earráid láithreach tras-chúl-bhealach: má chuirtear siocsach nó comhad ó chlár `epoll` faoi láimh do chrithe `io_uring`, gheofar `InvalidInput`, agus ní léimhtar ar an ndescrioptóir nach bhfuil ceangailte leis an gclár sin.
- Comhéadan eithne gan fhilleadh: mapáiltear míreanna submission queue, míreanna completion queue agus ceanntáisc fáinne roinnte beart ar bheart de réir ABI na heithne, agus deimhnítear le dearbhuithe méide agus fritháirimh ag am tiomsúcháin iad, gan dul trí leabharlann fhillte thríú páirtí.
- Comhchainteanna gnéithe céimseanacha: filltear ar bhratacha `EINVAL` le linn túsú fáinne de réir a mhéid a thacaíonn an eithne leo; iarrtar cuardach cóid oibríochta agus clárú tuairisceoirí fáinne a chumasú chomh mór agus is féidir, agus filltear ar chonair ghinearálta nuair nach mbíonn siad ar fáil.
- Múscailt hibrideach thraschroí: coinníonn `LinuxWake` comhartha dúisithe, `eventfd` agus tuairisceoir an fháinne sprice; ní spreagtar aon ghlao córais nuair nach bhfuil an eithne sprice ina codladh; idir eithní oibre téitear ar dtús trí sheachadadh náid-láimhseálaí le `IORING_OP_MSG_RING`, agus filleann gnáthshnáithe ar `eventfd`.
- Cealú neamhshioncronach agus aisghabháil dílleachtaí: nuair a chaitear an staid idir lámha de `OpFuture`, aistrítear úinéireacht maoláin chuig comhthéacs an tsliotáin agus scuatar cealú neamhshioncronach; tar éis filleadh moillithe ón eithne, scaoiltear an maolán, bloc a fuarthas ar iasacht ón bhfáinne mhaolán nó tuairisceoir nua-glactha.
- Feithimh aonseachbhailíochta: téann pollú deighilte agus seachbhailíochtaí sealadacha isteach sa ghnéas tríd an `submit_and_wait(1, ...)` céanna, ní págann an turas feithimh glaoch córas eile ar son seachbhailíochta.
- Athúsáid bhuaile sealadach: roinneann oscailtí bealaí gairid agus díscriogáil-ghabháil bheag an `ScratchPool` laistigh den tiomóir; athúsáitear buaile bealaí agus táblaí `iovec` de réir thuras, agus déanann an athbhreithniú saor a mhúnlaíocht de réir na gceartanna coimeáda.
- Aonlorgáil slóite: úsáideann tachairtí déanta aon `get_checked_mut` chun gléas a fhíordhéanamh agus slot a fháil ag an am céanna; scaoiltear déantaí slánaithe nó trécha go díreach, gan an tábla a chuardach arís.
- Díchomhaireamh comhshamhaithe: roinneann `LinuxFile` agus `LinuxSock` aon `Rc<OwnedFd>` aonghnéasach, coinníonn gach oibríocht sa sruth a clón; scríobhann `Drop` trí `file_drop` / `sock_drop` réamhshocaithe go sábháilte sa hennéad glaoigh, gan tasc a chur i gceann.
- Athbhreithniú saor coinníollach: déantar `has_dirty_reclaim` fíor amháin nuair atá leathanach athbhreithnitheach ag an slab, nuair atá rábaí athbhreithnithe arna clárú, nó nuair a sháraíonn an buaile staitseach na gceartanna coimeáda; mar sin is féidir leis an imlhá saor blocáil go héigeanta gan cuairt.
- Gearraigh saintréithe aonortha: `uring`, `poll`, agus `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — gach ceann acu faoi smacht compháirtheonacha neamhspleácha; ar spriocphointí neamh-Linux, comhpháirtear é mar chlaonleabhar folamh, a chinneann go bhféadfaidh an spás oibre uachtarach seiceáil tras-phlataform a dhéanamh.
- Tásáil ceanglais agus timpeallachta: léann an mhoduil `tune` `topology/core_type` agus `cpu_capacity` chun croíleataí Perf/Eff a aithint (nuair atá comhad in-annam nó luach in-annam, measar gach ceann mar Perf), leanann sé slua cgroup v2 den phróis ar `cpu.max` (nó `cpu.cfs_quota_us` faoi mhuinte `cpu,cpuacct` v1) chun cotaí CPU a mhíniú, agus úsáideann sé sraith ACPI nó stádas baictéire chun mód ísealfuinnimh a aithint; cuireann `profile_env` an toradh le chéile mar `ProfileEnv`. Soláthraíonn `probe_eff_cpu_li` liosta croíleataí fuinnimh i ndáimh amháin, cuirtear `confine_eff_cpu` oibreoirí blocála ar an ngrúpa sin, agus `bind_local_numa` shocraíonn `MPOL_PREFERRED` ar an nód NUMA don chéad chruach ceadaithe; úsáideann gairithe a bhfuil an toipeolaíocht acu `bind_local_numa_node` chun nód a shonrú go díreach; filleadar `false` gan theip nuair nach dtacaíonn an croíleata, nuair nach leor cead, nó nuair a bhfuil an nód thar srianta.
- Bunphrionsail Linux comhroinnte: toipeolaíocht, cloig, innlín comhartha, scanadh comhthaigh bheartaíochta, cruthú próiseas, cuimhne chomhroinnte, faire comhaid, agus TLS croíleata — á gcur san áireamh go lúchramhach ag [hio_linux_sys](https://docs.rs/hio_linux_sys); ní dhéanann an crate seo ach ceangal comhaontais agus ath-asgabháil.

## Geataí Gnéithe

| Ainm saintréithe   | Ag oscló i gcomhar   | Comas nua                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Saintréithe réamhshocraithe | `uring`, `poll`       | Dá chúl-bhealach in roghnú                                                                                   |
| `uring`  | Gan                  | Ciorcal comhlánaithe `io_uring`, cód oibre `op_code` bunaidh                                                  |
| `poll`   | `hio_epoll`           | Ciorcal réidh `epoll`                                                                             |
| `net`    | Gan                  | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` a roinntean don dá chúl-bhealach; tábla suímh comhaid shéinge do `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; buaiclár buafair do ghlacadh paicéad (gach `ENOBUFS` ath-ghabháil) agus `SEND_ZC` do `io_uring`, tiomáint réidh seoladh/gabháil do `epoll`   |
| `ktls`   | Gan                  | Suiteáil eochracha `SOL_TLS` / `TCP_ULP`; nuair a bhíonn `tcp` oscailte freisin, cuireann `LinuxSock` `AsKtlsFd` i bhfeidhm                      |
| `udp`    | `net`                 | `UdpDriver`, glacadh/seoladh 64 paicéad sa bheart agus bealach tapa neamh-blocála; GSO/GRO cuimsiú gearrthe do `io_uring` fosta                   |
| `uds`    | `net`                 | Cur i bhfeidhm `UdsDriver`, cosúil `AF_UNIX` agus sioscaigh chomhtháthaithe — ceangal/ghabháil/seoladh asioncronach                                       |
| `fs`     | Gan                  | `LinuxFile`, léamh/scribhne fhinnte `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, slocadh roimhrea agus bainistíocht chomhthaigh            |
| `signal` | Gan                  | `SignalDriver`, `LinuxSignal`; próiseáil `sigaction` agus suíomh descrioptóra tógála comhroinnte ag an dá chúl-bhealach                   |
| `shm`    | Gan                  | `ShmDriver` agus `LinuxShm`                                                                      |
| `proc`   | Gan                  | `ProcSpawnDriver`, `proc_spawn` agus `proc_kill`                                                  |
| `tty`    | Gan                  | `TtyDriver` agus `LinuxRawGuard`                                                                 |
| `watch`  | Gan                  | `WatchDriver`, faire ar chomhthaigh, fanacht le críochnú próisis, agus fanacht le descrioptóirí bunaidhe                                           |

Teastaíonn `uring` nó `poll` ar a laghad, nó teipeann compháiriú ar sprioc Linux. Nuair a bhíonn `fs` agus `tcp` oscailte in éineacht, cuireann `LinuxDriver` `SendFileDriver` i bhfeidhm ina theannta sin: `splice` trí phool piobaí do `io_uring`, `sendfile` do `epoll`.

## Leagan Amach na gComhad

Ní choinníonn an crate seo ach roghnú cúl-bhalaigh agus sraith lámhshlabhairt inistriontaí; tá cur i bhfeidhm na dá chiorcal tionscnacha i gcrate cúl-bhalaigh gach ceann acu.

- `src/lib.rs`: eagrú modúl, geataíocht ghnéithe agus onnmhairí poiblí fhréamh an chráta.
- `src/tune.rs`: Cineálacha P/E croíleata agus liosta croíleataí fuinnimh, cotaí cgroup CPU, stádas ísealfuinnimh agus tásáil ceangail áitiúil NUMA.
- `src/select/mod.rs`: Roghnú `LinuxBackend`, tásáil aonair, agus aistriú comhaontais do `LinuxDriver` / `LinuxWake` / `LinuxPlatform` agus comhdaithithe gach lámhshlabhairt.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` a roinntean don dá chúl-bhealach, agus suiteáil `AsKtlsFd` eochrach do `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: aistriú comhaontais gach tiomána de réir an chúl-bhalaigh reatha chuig `io_uring` nó `epoll`.
- Cuirtear toipeolaíocht, cloig, innlín comhartha, scanadh comhthaigh bheartaíochta, cruthú próisis, cuimhne chomhroinnte, faire comhaid, agus TLS croíleata i bhfeidhm ag hio_linux_sys; ní dhéanann fréamh an chrate ach ath-asgabháil `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` agus eangartha kTLS.
- Tá an cur i bhfeidhm comhlánaithe `io_uring` (ABI croíleata, cláire, cealaí, tógáil, sioscaigh, buaiclár buafair agus bunphrionsail chomhaid) suite ag [hio_uring](https://docs.rs/hio_uring).
- Tá an cur i bhfeidhm réidh `epoll` suite ag [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: taispeántas ar mhúscailt thras-snáithe, ar oibríocht neamhní neamhshioncronach agus ar fhilleadh maoláin faoi theorainn ama.

## Úsáid agus Comhéadan

Freagraíonn an sampla iomlán inseolta seo a leanas do `examples/wake_cancel.rs`:

```rust
//! Tógáil mhuilíneach, oibríocht nialas asioncronach, agus filleadh buafair ama-srianta ar chlár tionscnacha Linux aonair.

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

  /// Taispeántas rith.
  pub fn run() -> io::Result<()> {
    // Níl oibríocht nialas bhunaidh agus suíomh ama-srianta ann ach ar chúl-bhealach comhlánaithe.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Ní choinníonn clach an chórais ghnátha aon chlár, mar sin is féidir léi an t-íomarca tionscnacha a ardú amháin.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Cuirtear an oibríocht nialas asioncronach ar an gciorcal céanna.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Coinníonn an t-ama-srianta an bhufair beo, agus filleann sí ar a shon ar an dtaobh sin nuair a éiríonn sí isteach.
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

### Roghnú cúl-bhalaigh

- Déanann `LinuxBackend::Auto` tásáil uathoibríoch mar réamhshocrú: tugtar tairbhe don athéagar comhcháith `HIO_LINUX_BACKEND` ar dtús, ansin léitear `/proc/sys/kernel/io_uring_disabled`, agus deiridh sé le tásáil fíor `io_uring_setup` amháin; úsáideann an cláire a thógtar rathach go díreach, gan cláire tásála a bhunaíonn.
- Glacann `HIO_LINUX_BACKEND` le `auto`, `uring`, `io_uring`, `epoll`, agus `poll`; filleadh `InvalidInput` do luachanna eile.
- Is féidir le `LinuxDriver::with_backend` cúl-bhealach a fhoriú go soiléir; filleadh `Unsupported` nuair a iarrtar cúl-bhealach nach bhfuil comhpháirteáilte.
- Fillid `LinuxDriver::backend` an t`IoUring` nó an t`Epoll` a úsáidtear i ndáirí.
- Is ionann `LinuxPlatform::new_driver` agus `LinuxDriver::new`, ag baint úsáide as an mód uathoibríoch.

### Tiománaí Bunúsach agus Múscailt Thraschroí

- Cuireann `LinuxPlatform` `Platform` i bhfeidhm, agus trí `new_driver` cruthaíonn sé `Rc<LinuxDriver>` atá ceangailte leis an snáithe reatha agus `LinuxWake` is féidir a aistriú thar shnáithe.
- Cuireann `LinuxDriver` `IoDriver` i bhfeidhm (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), agus soláthraíonn `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ina theannta sin, in éineacht le modhanna faire stádais (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Níl suíomh cláire bhunaidh ag cúl-bhealach `epoll`, filleadh nialas nó `false` do na modhanna faire sin, agus filleadh `Unsupported` do mhodhanna seolta.
- Cuireann `LinuxWake` `RemoteWake` i bhfeidhm, `wake` ar fáil do chlachaí gnáth, agus tugann `wake_from_core` foráil ar sheoladh díreach tríd an gcláire mianach nuair a bhíonn an gairithe ag coinníoll an chrithe agus an dá thaobh `io_uring`; ar an gcúis eile, téann sé ar ais chuig `eventfd`.
- Nochtaíonn `op_code` tairisigh chóid oibríochta `io_uring` a úsáideann na próbanna inmheánacha.

### Braiteolaíocht Tóipeolaíochta agus Clog

- Cuireann `LinuxTopo` `Topology` i bhfeidhm; léann sé CPU an chórais, nóid NUMA, grúpaí hipear-snáithe agus srianta cpuset/cgroup, agus soláthraíonn sé ceangal cleamhnais le heithní.
- Cuireann `LinuxClock` `Clock` i bhfeidhm; filleann `mono_now_ns` stampa ama nanaosecondach monataonach.
- Léiríonn `platform::IS_NATIVE` an bhfuil an tógáil reatha dírithe ar ardán Linux.

### Sóicéid Ghinearálta agus Tábla Comhad Seasta

Ní mór an ghné `net` a oscailt.

- Cuimsíonn `UnboundSock` an t-descrioptóir siocsachta bunaidh nach bhfuil ceangailte le clár tionscnacha ar leith fós (cuireann `AsRawFd` agus `AsFd` i bhfeidhm, `domain` / `sock_type` chun teaghlach comhaid agus cineál a fheiceáil), agus is féidir é a aistriú chuig an gcruach sprioc le `sock_adopt`.
- Comhdhéanta `LinuxSock` as athrú `io_uring` nó `epoll`, ag soláthar `raw_fd`, `domain`, `sock_type`, agus `detach_fd`; tá innéacs suímh comhaid shéinge `fixed_idx` ag an athrú `io_uring`, agus dí-chláraithear an suíomh go huathoibríoch nuair a dhísheasúnn an chleamhnú agus dúnann sé an t-descrioptóir.
- Soláthraíonn `LinuxBufPool` agus `LinuxManagedBuf` buafair ghlacadha á mbainistiú de réir fhoireann leathan, ag faire `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; tá `pbuf_active`, `enobuf_cnt`, agus `alloc` díreach ag an athrú `io_uring` ina theannta sin, agus á íoc ag an athrú `epoll` ar bhonn riachtanais trí thásáil bhearta an chroíleata.
- Cuireann an dá chúl-bhealach do `LinuxDriver` `NetDriver` i bhfeidhm (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` mar réamhshocrú); filleadh nialas don bhailíocht tábla comhaid shéinge (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) faoi `epoll`.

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

- Nuair a oscailtear an saintréith `fs`, asgabháiltear `LinuxFile` (`raw_fd` agus `AsRawFd`), cuireann `LinuxDriver` `FsDriver` i bhfeidhm, `Cap::direct_io` fíor, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (faoi `io_uring`, téann `SyncMode::Data` agus `SyncMode::Barrier` ar `IORING_FSYNC_DATASYNC`, faoi `epoll`, freagraíonn siad do `fdatasync`, téann `SyncMode::Full` ar `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mar réamhshocrú, in éineacht le `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Nuair a oscailtear `fs` agus `tcp` in éineacht, cuireann `LinuxDriver` `SendFileDriver::send_file_raw` i bhfeidhm: caithann `io_uring` piobaí páirteacha sa chruach agus iompraíonn sé limistéar comhaid go siocsach seolta beo le `splice`, agus déanann `epoll` an chéanna seoladh gan chóip trí `sendfile(2)`.
- Tacaíonn `io_uring` le buafair shéinge: cláraíonn `register_buf_li` `IORING_REGISTER_BUFFERS` le liosta `IoSliceRaw`, téann `file_read_fixed_at` agus `file_write_fixed_at` ar `READ_FIXED` / `WRITE_FIXED` de réir innéacs an tsuímh, ag sábháil chostas gléas leathainn gach aistriú; dí-chláraithear le `unregister_buf_li`, agus dí-chláraithear go huathoibríoch roimh an gcláire a dhúnamh nuair a dhísheasúnn an crithe.
- Is modh `unsafe` é `register_buf_li`: le linn an chláraithe, caithfidh seoladh agus fad an bhufair a bheith bailí, ní féidir iad a scaoileadh ná a athdhíriú. Níl tábla buafair shéinge ag cúl-bhealach `epoll`, filleadh `Unsupported` don chláradh, agus is oibríocht nialas é an dí-chláradh.

### Tras-thógáil Neamh-Linux

Ar spriocphointí neamh-Linux, ní asgabháiltear cineálacha crithe, eangartha agus comhaid, agus tá corp an chrate folamh, a chinneann go bhféadfaidh an spás oibre uachtarach compháiriú agus seiceáil tras-phlataform a chríochú i dtimpeallachtaí ar nós macOS agus Windows.
