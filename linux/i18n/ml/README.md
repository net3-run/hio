[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime-ന്റെ Linux ബാക്കൻഡ്; `io_uring` മൂലകേന്ദ്ര ഇന്റർഫേസിൽ നേരിട്ട് അടിസ്ഥാനപ്പെടുത്തി നിർമ്മിച്ചത്, സിംഗിൾ-കോർ എക്സിക്യൂഷൻ ലൂപ്പിന് ടോപ്പോളജി ഡിറ്റക്ഷൻ, മിക്സ്ഡ് വേക്കേപ്പ്, ഫിക്സഡ് ഫയൽ സ്ലോട്ടുകൾ, TCP, കേണൽ TLS, UDP ബാച്ച് പ്രോസസ്സിംഗും സെഗ്മെൻറ് അഗ്രിഗേഷനും, Unix ഡൊമെയ്ൻ സോക്കറ്റുകളും ഫയൽ ആസിൻക്രണസ് പ്രിമിറ്റീവുകളും നൽകുന്നു.

കംപ്ലീഷൻ-ടൈപ്പ് കേണൽ അഭ്യർത്ഥനകൾ മടങ്ങുന്നതുവരെ ബഫറുകളും ഡിസ്ക്രിപ്റ്റർ സ്റ്റേറ്റും പിടിച്ചിരിക്കുന്നു; സാധാരണ സിസ്റ്റം ത്രെഡുകൾ ഏതെങ്കിലും റിംഗിന്റെ അംഗമല്ല. `hio_linux` റിംഗ് ഇൻസ്റ്റാൻസുകൾ, ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ടുകളും ബഫർ പൂളുകളും ഒരൊറ്റ വർക്കർ കോറിൽ പിന്നുന്നു; ത്രെഡുകൾ കടന്ന് പങ്കിടുന്ന ഒരേയൊരു വേക്ക് ഹാൻഡിളാണ് `LinuxWake`; വേക്കിംഗ് പ്രധാന്യം ഷെയർഡ് ആട്ടോമിക് അവേക്ക് ഫ്ലാഗിന് നൽകുന്നു, ഒരേ പ്രോസസ്സിലെ വർക്കർ കോറുകൾ മെസ്സേജ് റിംഗിലൂടെ നേരിട്ട് കംപ്ലീഷൻ ഇവന്റുകളെ ഡെലിവർ ചെയ്യാം.

## പ്രധാന സവിശേഷതകൾ

- ക്രോഡ് ഏൻകാപ്പ്ഷൻ കേണൽ ഇന്റർഫേസ്: സബ്മിഷൻ ക്യൂ ഇൻട്രികൾ, കംപ്ലീഷൻ ക്യൂ ഇൻട്രികളും ഷെയർഡ് റിംഗ് ഹെഡറുകളും കേണൽ ABI-യിലൂടെ ബൈറ്റ്-ബൈ-ബൈറ്റ് മേപ്പ് ചെയ്യുന്നു; കംപൈൽ-ടൈം സൈസ് ഉം ഓഫ്സെറ്റ് അസേർഷനുകളാൽ പ്രമാണം ചെയ്യുന്നു; മൂന്നാം വകുപ്പ് ഏൻകാപ്പ്ഷൻ ലൈബ്രികൾ വഴി എല്ലാം.
- പ്രോഗ്രെസീവ് ഫീച്ചർ നെഗോഷ്യേഷൻ: റിംഗ് ഇനിഷ്യലൈസേഷൻ കേണൽ വേർഷൻ സപ്പോർട്ട് അടിസ്ഥാനമാക്കി `EINVAL` ഫ്ലാഗുകൾ ഫാൾബാക്ക് ചെയ്യുന്നു; ഓപ്കോഡ് പ്രോബിംഗും റിംഗ് ഡിസ്ക്രിപ്റ്റർ രജിസ്ട്രേഷനും സാധ്യതപ്രകാരം ഇനേബിൾ ചെയ്ത്, ലഭ്യമല്ലാത്തപ്പോൾ ജനറിക് പാത്തിലേക്ക് ഫാൾബാക്ക് ചെയ്യുന്നു.
- മിക്സ്ഡ് ക്രോസ്-കോർ വേക്കേപ്പ്: `LinuxWake` അവേക്ക് ഫ്ലാഗ്, `eventfd`, ടാർഗെറ്റ് റിംഗ് ഡിസ്ക്രിപ്റ്റർ എന്നിവ പിടിച്ചിരിക്കുന്നു; ടാർഗെറ്റ് കോർ സ്ലീപ്പിൽ അല്ലെങ്കിൽ സിസ്റ്റം കോൾ ട്രിഗർ ചെയ്യുന്നില്ല, ക്രോസ്-വർക്കർ-കോർ പ്രധാന്യം `IORING_OP_MSG_RING` പരമാവധി-ഹാൻഡിളെ ഡെലിവറിക്ക് നൽകുന്നു, സാധാരണ ത്രെഡുകൾ `eventfd`-ലേക്ക് ഫാൾബാക്ക് ചെയ്യുന്നു.
- ആസിൻക്രണസ് കാൻസലേഷനും ഓർഫൻ റീക്ലെയിം: `OpFuture` ഇൻ-ഫ്ലൈറ്റ് സ്റ്റേറ്റ് ഡ്രോപ്പ് ചെയ്യുമ്പോൾ ബഫർ ഓണർഷിപ്പ് സ്ലോട്ട് കോൺടെക്സിലേക്ക് കൈമാറുകയും ആസിൻക്രണസ് കാൻസലേഷൻ ക്യൂ ചെയ്യുകയും ചെയ്യുന്നു; കേണൽ ഡലേഡ് റിട്ടേറിന് ശേഷം ബഫർ, ബഫർ റിംഗ് ബോഴ്ഡ് ബ്ലോക്കോ, പുതിയ റിസീവ്ഡ് ഡിസ്ക്രിപ്റ്ററോ റിലീസ് ചെയ്യുന്നു.
- ഒറ്റ സമർപ്പണ പ്രതീക്ഷ: വേക്കുപോളിംഗും സ്റ്റേജഡ് സബ്മിഷനും ഒരേ `submit_and_wait(1, ...)` വഴി കേർണലിലേക്ക് പ്രവേശിക്കുന്നു; പ്രതീക്ഷ റൗണ്ട് സമർപ്പണത്തിനായി ഒരു അധിക സിസ്റ്റം കോൾ നൽകേണ്ടി വരില്ല.
- താൽക്കാലിക ബഫർ പുനരുപയോഗം: ചെറു-പാത ഓപ്പനും ചെറിയ scatter-gather-ഉം ഡ്രൈവറിലെ `ScratchPool` പങ്കിടുന്നു; പാത ബഫറും `iovec` ടേബിളും റൗണ്ട്‌വാരം പുനരുപയോഗിക്കപ്പെടുന്നു; ഖരവില സമയത്ത് റിസർവ്വ് നിയന്ത്രണം അനുസരിച്ച് തിരിച്ചെടുക്കൽ ത്രോട്ടിൽ ചെയ്യപ്പെടുന്നു.
- ഒറ്റ സ്ലോട്ട് തിരയൽ: പൂർത്തീകരണ ഇവന്റുകൾ ഒറ്റ `get_checked_mut` വഴി ജനറേഷൻ പരിശോധിച്ചും സ്ലോട്ട് നേടിയും ചെയ്യുന്നു; റിലീസ് ചെയ്തതോ കാലാവധി കഴിഞ്ഞതോ ആയ പൂർത്തീകരണങ്ങൾ നേരിട്ട് തള്ളിക്കളയുന്നു; ടേബിൾ വീണ്ടും തിരയുന്നില്ല.
- സിംക്രണ ഡിസ്‌ട്രക്ഷൻ: `LinuxFile` ഉം `LinuxSock` ഉം ഒരൊറ്റ `Rc<OwnedFd>` പങ്കിടുന്നു; പ്രക്ഷേപണത്തിലുള്ള ഓരോ ഓപ്പറേഷനും ക്ലോൺ ധരിച്ചു നിൽക്കുന്നു; `Drop` ഡിഫോൾട്ട് `file_drop` / `sock_drop` വഴി കാൾ ചെയ്ത ത്രെഡിൽ cancellation-safe-മായി റിലീസ് ചെയ്യുന്നു; ടാസ്‌ക്‌കൾ ക്യൂ ചെയ്യുന്നില്ല.
- നിബന്ധനപ്രകാരം ഖരവില തിരിച്ചെടുക്കൽ: `has_dirty_reclaim` slab-ൽ റീക്കോംബ് ചെയ്യാവുന്ന പേജുകൾ പ്രത്യക്ഷപ്പെടുകയാണെങ്കിൽ, റീക്കോംബ് ഹൂക്കുകൾ രജിസ്റ്റർ ചെയ്തിരിക്കുകയാണെങ്കിൽ, അല്ലെങ്കിൽ സ്റ്റേജഡ് ബഫർ റിസർവ്വ് നിയന്ത്രണം മറികടന്നാൽ മാത്രം true ആക്കുന്നു; അതിനാൽ idle loop അനന്തത ബ്ലോക്ക് ചെയ്യാം, spin ചെയ്യാതെ.
- ഓർത്തോഗണൽ ഫീച്ചർ സ്ലൈസുകൾ: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` എന്നിവ ഓരോന്നും സ്വതന്ത്രമായി ഫീച്ചർ-ഗേറ്റഡ് കംപൈലേഷൻ; നോൺ-Linux ടാർഗെറ്റുകൾ സാധാരണമായും കംപൈൽ ചെയ്യാം, `LinuxError` മാത്രം എക്സ്പോർട്ട് ചെയ്യുന്നു.

## ഫീച്ചർ ഗേറ്റിംഗ്

| ഫീച്ചർ പേര്           | ബന്ധിത ഓൺ                       | പുതിയ കഴിവുകൾ                                                                                                                        |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ഡീഫോൾട്ട് ഖാലി ഫീച്ചർ | ഇല്ല                            | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                 |
| `net`                 | ഇല്ല                            | സ്പാർസ് ഫിക്സഡ് ഫയൽ സ്ലോട്ട് ടേബിൾ, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                    |
| `tcp`                 | `net`                           | `TcpDriver` ഇംപ്ലമെന്റേഷൻ, ബഫർ റിംഗ് മാനേജ്ഡ് റിസപ്ഷൻ (ഇതിലുൾപ്പെടെ `ENOBUFS` റീഫിൽ) ഉം `SEND_ZC` zero-copy റൈറ്റ് ഫാൾബാക്ക്         |
| `ktls`                | ഇല്ല (`tcp` ഒരേസമയം ഓൺ ആവേണ്ടി) | `SOL_TLS` / `TCP_ULP` കീ ഇൻസ്റ്റോളേഷൻ ഉം `AsKtlsFd`                                                                                  |
| `udp`                 | `net`                           | `UdpDriver` ഇംപ്ലമെന്റേഷൻ, 64 പാക്കറ്റ് ബാച്ച് സെൻഡ/റിസീവ്, GSO/GRO സെഗ്മെൻ്റ് അഗ്രിഗേഷൻ ഉം നോൺ-ബ്ലോക്കിംഗ് ബർസ്റ്റ് ഫാസ്റ്റ്-പാത്ത് |
| `uds`                 | `net`                           | `UdsDriver` ഇംപ്ലമെന്റേഷൻ, `AF_UNIX` പാത്ത് ഉം അബ്സ്ട്രാക്ട് സോക്കറ്റുകൾക്ക് ആസിൻക്രണസ് കണക്ഷൻ സ്റ്റാർട്ട്/റിസീവ്                    |
| `fs`                  | ഇല്ല                            | `LinuxFile`, `FsDriver`定点 read/write, `O_DIRECT`, `fsync`/`fdatasync`, പ്രീ-ആലോക്കേഷനും ഡയറക്ടറി മാനേജ്മെന്റും                     |

`fs` ഉം `tcp` എന്നിവ ഒരേസമയം ഓൺ ചെയ്യുമ്പോൾ, `LinuxDriver` അധികമായി `SendFileDriver` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; പൈപ്പ് പൂളിന് ശരണമാക്കി `splice` വഴി ഫയൽ-തൊട്-സോക്കറ്റ് zero-copy ട്രാൻസഫർ പൂർത്തിയാക്കുന്നു.

## ഫയൽ ലേഔട്ട്

- `src/lib.rs`: മൊഡ്യൂൾ ഓർഗനൈസേഷൻ, ഫീച്ചർ ഗേറ്റിംഗ് ഉം crate root പബ്ലിക് എക്സ്പോർട്ടുകൾ.
- `src/error.rs`: `LinuxError` ഉം `io::Error`-ലേക്കുള്ള കൺവേർഷൻ.
- `src/topo.rs`: `LinuxTopo` ടോപ്പോളജി റീസൊല്യൂഷൻ (cgroup/cpuset ക്വോട്ടകൾ പാലിച്ച്) ഉം `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` കേണൽ ഘടനകൾ, കോൺസ്റ്റാൻറ്റുകൾ, `op_code` ഉം സിസ്റ്റം കോൾ ഏപ്പിംഗുകൾ.
- `src/uring/ring.rs`: റിംഗ് മെമ്മറി മേപ്പിംഗ്, സബ്മിഷൻ ഉം കംപ്ലീഷൻ കഴ്സർ അഡ്വാൻസ്മെന്റ്.
- `src/uring/mod.rs`: `LinuxPlatform` ഉം `LinuxDriver` ഇവന്റ് ലൂപ്പ് ഇംപ്ലമെന്റേഷൻ.
- `src/wake.rs`: ആട്ടോമിക് അവേക്ക് ഫ്ലാഗ്, `eventfd` ഉം മെസ്സേജ് റിംഗ് വേക്ക ഇംപ്ലമെന്റേഷൻ `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` കാൻസൽ/റീക്ലെയിം സ്റ്റേറ്റ് മഷീനും ടൈംഔട്ട് പ്രിമിറ്റീവുകളും.
- `src/net.rs`: സ്പാർസ് ഫിക്സഡ് ഫയൽ സ്ലോട്ടുകൾ, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ഉം `NetDriver`.
- `src/bufring.rs`: കേണൽ-രജിസ്റ്റർ ചെയ്ത ബഫർ റിംഗ് `PbufRing` ഉം സ്ലോട്ട് റീക്ലമേഷൻ.
- `src/tcp.rs`: `TcpDriver`, വെക്ടർ സെൻഡ/റിസീവ് ഉം `MSG_FASTOPEN` കണക്ഷൻ സ്റ്റാബ്ലിഷ്മെന്റ്.
- `src/tcp_zc.rs`: മാനേജ്ഡ് പാക്കറ്റ് റിസപ്ഷൻ, ബഫർ റിംഗ് `ENOBUFS` സെൽഫ്-ഹീലിംഗ് ഉം `SEND_ZC` zero-copy സെൻഡ്.
- `src/ktls.rs`: `SOL_TLS` കീ ഘടനകളും `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO കൺട്രോൾ മെസ്സേജ് എൻകോഡിംഗ്/ഡീകോഡിംഗ് ഉം ലഭ്യമല്ലാത്ത കേണലുകൾക്ക് ഓട്ടോ-ഫാൾബാക്ക്.
- `src/uds.rs`: `UdsDriver` ഉം ഓർഫൻ കണക്ഷൻ റിസീവ്ഡ് ഡിസ്ക്രിപ്റ്റർ റീക്ലമേഷൻ.
- `src/fs.rs`: `LinuxFile` ഉം `FsDriver` പൂർണ്ണമായ ആസിൻക്രണസ് ഫയൽ, ഡയറക്ടറി, സിംക് പ്രിമിറ്റീവുകൾ.
- `src/splice.rs`: പൈപ്പ് പൂൾ മാനേജ്മെന്റ് ഉം `SendFileDriver`.
- `examples/wake_cancel.rs`: ക്രോസ്-ത്രിഡ് വേക്കേപ്പ്, ആസിൻക്രണസ് നോ-ഓപ്, ടൈംഔട്ട് ബഫർ റിട്ടേൺ ഡെമോ.

## ഉപയോഗവും ഇന്റർഫേസും

താഴെ പറയുന്ന പൂർണ്ണമായും റണ്ണബിൾ ഉദാഹരണം `examples/wake_cancel.rs`-ന് അനുസരിച്ചതാണ്:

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

### അടിസ്ഥാന ഡ്രൈവറും ക്രോസ്-കോർ വേക്കേപ്പും

- `LinuxPlatform` `Platform` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; `new_driver` വഴി തற்பുദ്ധ ത്രെഡിന് ബൈൻഡ് ചെയ്ത `Rc<LinuxDriver>` ഉം ത്രെഡുകൾ കടന്ന് പാസ് ചെയ്യാനാവുന്ന `LinuxWake` ഉം സൃഷ്ടിക്കുന്നു.
- `LinuxDriver` `IoDriver` നടപ്പാക്കുന്നു (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) കൂടാതെ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` എന്നിവയും സ്റ്റേറ്റ് നിരീക്ഷണ രീതികളും (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) നൽകുന്നു.
- `LinuxWake` `RemoteWake` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; `wake` സാധാരണ ത്രെഡുകൾക്കാണ്; `wake_from_core` കോളിംഗ് ത്രെഡ് ഡ്രൈവർ പിടിച്ചിരിക്കുമ്പോൾ മെസ്സേജ് റിംഗ് ഡൈറക്റ്റ് ഡെലിവറി പ്രധാന്യം നൽകുന്നു.
- `op_code` ഇന്റേഴ്ണൽ പ്രോബുകൾ ഉപയോഗിക്കുന്ന `io_uring` ഓപ്കോഡ് കോൺസ്റ്റാൻറ്റുകൾ എക്സ്പോസ് ചെയ്യുന്നു.

### ടോപ്പോളജി ഡിറ്റക്ഷനും ക്ലോക്കും

- `LinuxTopo` `Topology` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; സിസ്റ്റം CPU, NUMA നോഡുകൾ, SMT ഗ്രൂപ്പുകളും cpuset/cgroup ലിമിറ്റുകളും റീഡ് ചെയ്ത് കോർ ഫിനീറ്റി ബൈൻഡിംഗ് നൽകുന്നു.
- `LinuxClock` `Clock` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; `mono_now_ns` മോണോടോണിക് നാനോസെക്കൻഡ് ടൈംസ്റ്റാമ്പ് റിട്ടേൺ ചെയ്യുന്നു.
- `platform::IS_NATIVE` തற்பുദ്ധ ബിൽഡ് Linux പ്ലാറ്റ്ഫോമിലേക്ക് ടാർഗെറ്റ് ചെയ്യുന്നു എന്ന് സൂചിപ്പിക്കുന്നു.

### ജനറൽ സോക്കറ്റുകളും ഫിക്സഡ് ഫയൽ ടേബിളും

`net` ഫീച്ചർ ഓൺ ആയിരിക്കണം.

- `UnboundSock` ഒരു നിർദ്ദിഷ്ട `io_uring` റിംഗിന് ബൈൻഡ് ചെയ്യാത്ത ലോ-ലെവൽ സോക്കറ്റ് ഡിസ്ക്രിപ്റ്ററുകൾ വടക്കുന്നു (`AsRawFd` ഉം `AsFd` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; `domain` / `sock_type` പ്രോട്ടോക്കോൾ ഫാമിലിയും ടൈപ്പും കാണാനാണ്); `sock_adopt` വഴി ടാർഗെറ്റ് കോറിൽ മൈഗ്രേറ്റ് ചെയ്യാം.
- `LinuxSock` ഓപ്ഷണൽ ഫിക്സഡ് ഫയൽ സ്ലോട്ട് ഇൻഡക്സ് (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) മൗണ്ട് ചെയ്യുന്നു; ഓണർഷിപ്പ് ഡിസ്റ്റ്രക്ഷനിൽ സ്ലോട്ട് ഔൺ-രജിസ്റ്റർ ചെയ്ത് ഡിസ്ക്രിപ്റ്റർ ഓട്ടോമാറ്റിക് ആയി ക്ലോസ് ചെയ്യുന്നു.
- `LinuxBufPool` ഉം `LinuxManagedBuf` പേജ്-ആരീന മാനേജ്ഡ് റിസീവ് ബഫറുകൾ നൽകുന്നു; കേണൽ ബഫർ റിംഗ് രജിസ്ട്രേഷൻ സപ്പോർട്ട് ചെയ്യുന്നു (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver` നടപ്പാക്കുന്നു (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ഡിഫോൾട്ട് `sock_drop`) കൂടാതെ fixed file table നിരീക്ഷണവും പോളിംഗ് ഇന്റർഫേസുകളും (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) നൽകുന്നു.

### TCP ട്രാൻസ്മിഷനും കേണൽ എൻക്രിപ്ഷനും

- `tcp` ഫീച്ചർ ഓൺ ചെയ്ത ശേഷം, `LinuxDriver` `TcpDriver` ഇംപ്ലമെന്റ് ചെയ്യുന്നു, ഇതിൽ ഉൾപ്പെടുന്നത്: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO കണക്ഷൻ സപ്പോർട്ട്), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ഉം `tcp_shutdown` എന്നിവ.
- `tcp` ഉം `ktls` എന്നിവ ഒരേസമയം ഓൺ ചെയ്യുമ്പോൾ, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` കോൺസ്റ്റാൻറ്റുകൾ ഉം `TlsCryptoInfo` സീരീസ് ഘടനകൾ എക്സ്പോർട്ട് ചെയ്യുന്നു; `LinuxSock` സപ്പോർട്ട് ചെയ്യുന്ന `AsKtlsFd` വഴി കേണലിലേക്ക് TX/RX കീകൾ ഇൻജക്ട് ചെയ്യാം.

### UDP ബാച്ച് പ്രോസസ്സിംഗും സെഗ്മെൻ്റ് അഗ്രിഗേഷനും

`udp` ഫീച്ചർ ഓൺ ആയിരിക്കണം.

- `LinuxDriver` `UdpDriver` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; ഇതിൽ സിംക് കോൺഫിഗ് (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ആസിൻക്രണസ് സിംഗിൾ-പാക്കറ്റ് ഉം ബാച്ച് സെൻഡ/റിസീവ് (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), നോൺ-ബ്ലോക്കിംഗ് ഫാസ്റ്റ്-പാത്ത് (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) എന്നിവ ഉൾപ്പെടുന്നു.
- ഒരോ ബാച്ചിനും പരമാവധി 64 ഡാറ്റാഗ്രാമുകൾ; GSO സിംഗിൾ-പാക്കറ്റ് പേലോഡ് പരമാവധി പ്രോട്ടോക്കോൾ ഫാമിലി പ്രകാരം IPv4 65507 ബൈറ്റ് / നേറ്റീവ് IPv6 65487 ബൈറ്റ് എന്ന് നിയന്ത്രിക്കുന്നു (`gso_max_seg` പ്രോബ് ഫെയിലിയോ ഡീഗ്രേഷനോ ഉണ്ടെങ്കിൽ 1 റിട്ടേൺ ചെയ്യുന്നു); കേണൽ `UDP_SEGMENT` സപ്പോർട്ട് ചെയ്യാതിരിക്കാമോ ലിമിറ്റ് മറിച്ചടങ്ങുമ്പോഴോ ഓട്ടോമാറ്റിക് സ്പ്ലിറ്റ് ചെയ്തോ `sendmmsg` പാത്തിലേക്ക് മാറിയോ സെൻഡ് ചെയ്യുന്നു.

### Unix ഡൊമെയ്ൻ സോക്കറ്റുകൾ

`uds` ഫീച്ചർ ഓൺ ആയിരിക്കണം.

- `LinuxDriver` `UdsDriver` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` എന്നിവ നൽകുന്നു, പാത്ത് ഉം അബ്സ്ട്രാക്ട് നെയിംസ്പേസ് സോക്കറ്റുകളും സപ്പോർട്ട് ചെയ്യുന്നു.

### ഫയൽ ഓപറേഷനുകളും zero-copy സെൻഡുകളും

- `fs` ഫീച്ചർ ഓൺ ചെയ്താൽ `LinuxFile` (`raw_fd` ഉം `AsRawFd` ഉം) എക്സ്പോർട്ട് ചെയ്യുന്നു; `LinuxDriver` `FsDriver` നടപ്പാക്കുന്നു; `direct_supported` പ്രോബ്, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ഉം `SyncMode::Barrier` ഉം `IORING_FSYNC_DATASYNC` വഴി), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ഡിഫോൾട്ട് `file_drop` എന്നിവയും, കൂടാതെ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` എന്നിവയും നൽകുന്നു.
- `fs` ഉം `tcp` എന്നിവ ഒരേസമയം ഓൺ ചെയ്യുമ്പോൾ, `LinuxDriver` `SendFileDriver::send_file_raw` ഇംപ്ലമെന്റ് ചെയ്യുന്നു; കോർ-ആന്റർനൽ പെയിർഡ് പൈപ്പുകൾ കാഷ് ചെയ്ത് `splice` വഴി ഫയൽ റീജീങ്ങളെ സ്റ്റ്രീം സോക്കറ്റിലേക്ക് ആസിൻക്രണസ് ആയി ട്രാൻസ്ഫർ ചെയ്യുന്നു.

### നോൺ-Linux ക്രോസ്-ബിൽഡ്

നോൺ-Linux ടാർഗെറ്റുകളിൽ ഡ്രൈവർ, നെറ്റ്വർക്ക്, ഫയൽ ടൈപ്പുകൾ എക്സ്പോർട്ട് ചെയ്യില്ല; `LinuxError` ഉം `From<LinuxError> for io::Error` മാത്രം നിലനിർത്തുന്നു; മുകളിലെ വർക്കസ്പേസ് macOS, Windows തുടങ്ങിയ പ്ലാറ്റ്ഫോമുകളിൽ ക്രോസ്-പ്ലാറ്റ്ഫോം കംപൈലേഷനും ചെക്കുകളും പൂർത്തിയക്കാൻ ഉറപ്പുവരുത്തുന്നു.
