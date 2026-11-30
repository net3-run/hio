[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio ಚಾಲನಾ ಕಾಲದ Linux ಹಿನ್ನೆಲೆ, ನೇರವಾಗಿ `io_uring` ಮೂಲ ಕರ್ನಲ್ ಅಂತರಮುಖದ ಆಧಾರದ ಮೇಲೆ ಕಾರ್ಯಗತಗೊಳಿಸಲಾಗಿದೆ, ಏಕ-ಕೋರ್ ಎಕ್ಸಿಯೂಶನ್ ಲೂಪ್‌ಗೆ ಟೋಪಾಲಜಿ ಪತ್ತೆ, ಮಿಶ್ರ ಎವೇಕ್, ಗಣಿಬಡಿ ಫೈಲ್ ಸ್ಲಾಟ್‌ಗಳು, TCP, ಕರ್ನಲ್ TLS, UDP ಬ್ಯಾಚ್ ಪ್ರೊಸೆಸಿಂಗ್ ಮತ್ತು ವಿಭಾಗ ಸಂಯೋಜನೆ, Unix ಡೊಮೇನ್ ಸಾಕೆಟ್‌ಗಳು ಮತ್ತು ಫೈಲ್ ಅಸಿಂಕ್ರೋನಸ್ ಪ್ರಿಮಿಟಿವ್‌ಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ.

ಕಂಪ್ಲೀಷನ್-ಟೈಪ್ ಕರ್ನಲ್ ಅನುರೋಧಗಳು ಮರಳುವವರೇ ಪರ್ಯಂತ ಬಫರ್ ಮತ್ತು ವಿವರಣಾ ಸ್ಥಿತಿಯನ್ನು ಹಿಡಿದಿರಲಾಗಿರುತ್ತವೆ, ಸಾಮಾನ್ಯ ಸಿಸ್ಟಂ ಥ್ರೆಡ್‌ಗಳು ಯಾವುದೇ ಲೂಪ್‌ಗೆ ಸೇರಿರುವುದಿಲ್ಲ. `hio_linux` ಲೂಪ್ ಉದಾಹರಣೆ, ಇನ್-ಫ್ಲೈಟ್ ಸ್ಲಾಟ್ ಮತ್ತು ಬಫರ್ ಪೂಲ್‌ಗಳನ್ನು ಏಕ-ವರ್ಕರ್ ಕೋರ್‌ಗೆ ಗಣಿಬಡಿ ಮಾಡಿ, ಥ್ರೆಡ್-ಅಂತರ ಸಹಭಾಗದ್ಯ ಎವೇಕ್ ಹ್ಯಾಂಡಲ್ `LinuxWake` ಮಾತ್ರ ಹಂಚಿಕೊಳ್ಳುತ್ತದೆ; ಎವೇಕ್ ಆದ್ಯತೆ ಸಹಭಾಗದ್ಯ ಆಟಮಿಕ್ ಅಲ್ಯಾರ್ಟ್ ಫ್ಲ್ಯಾಗ್ ಮೂಲಕ ಹೋಗುತ್ತದೆ, ಏಕ ಪ್ರಕ್ರಿಯೆಯ ವರ್ಕರ್ ಕೋರ್‌ಗಳು ಮೆಸೇಜ್ ಲೂಪ್ ಮೂಲಕ ಕಂಪ್ಲೀಷನ್ ಘಟನೆಗಳನ್ನು ನೇರವಾಗಿ ಸಲ್ಲಿಸಬಹುದು.

## ಮೂಲ ಕಲಾಂಶಗಳು

- ಶೂನ್ಯ ವಿನ್ಯಾಸ ಕರ್ನಲ್ ಅಂತರಮುಖ: ಸಬ್ಮಿಶನ್ ಕ್ಯೂ ಅಯ್ತೆಂ, ಕಂಪ್ಲೀಷನ್ ಕ್ಯೂ ಅಯ್ತೆಂ ಮತ್ತು ಸಹಭಾಗದ್ಯ ಲೂಪ್ ಹೆಡರ್‌ಗಳನ್ನು ಕರ್ನಲ್ ABI ಪ್ರಕಾರ ಬೈಟ್-ಬೈಟ್ ಮ್ಯಾಪ್ ಮಾಡಲಾಗಿದೆ, ಕಂಪೈಲ್-ಟೈಮ್ ಗಾತ್ರ ಮತ್ತು ಆಫ್‌ಸೆಟ್ ಧರ್ಮಗಳಿಂದ ಪರಿಶೀಲಿಸಲಾಗಿದೆ, ಮೂರನೇ ಪಕ್ಷದ ವಿನ್ಯಾಸ ಲೈಬ್ರೇರಿಗಳ ಮೂಲಕ ಅಲ್ಲ.
- ಹಂತವಾರು ಫೀಚರ್ ಸಹಸಮಗೊಳಿಸುವಿಕೆ: ಲೂಪ್ ಉಪಯೋಗದ ಆಧಾರದ ಮೇಲೆ ಕರ್ನಲ್ ಆವೃತ್ತಿ ಬೆಂಬಲದ ಮಟ್ಟದ ಆಧಾರದ ಮೇಲೆ `EINVAL` ಫ್ಲ್ಯಾಗ್‌ಗಳಿಗೆ ರಿಫಲ್ ಮಾಡುತ್ತದೆ, ಒಪ್‌ಕೋಡ್ ಪತ್ತೆ ಮತ್ತು ಲೂಪ್ ವಿವರಣಾಂಕ ನೋಂದಣಿ ಇವೆರಡೂ ಪ್ರಯತ್ನಿಸಿ ಉಪಯೋಗಿಸಿ, ಇಲ್ಲದಿದ್ದಾಗ ಸಾಮಾನ್ಯ ಪಾಥ್‌ಗೆ ಮರಳುತ್ತವೆ.
- ಮಿಶ್ರ ಕೋರ್-ಅಂತರ ಎವೇಕ್: `LinuxWake` ಅಲ್ಯಾರ್ಟ್ ಫ್ಲ್ಯಾಗ್, `eventfd` ಮತ್ತು ಲಕ್ಷ್ಯ ಲೂಪ್ ವಿವರಣಾಂಕವನ್ನು ಹೊಂದಿದೆ; ಲಕ್ಷ್ಯ ಕೋರ್ ನಿದ್ದೆಯಲ್ಲಿದ್ದಾಗ ಸಿಸ್ಟಂ ಕಾಲ್ ಪ್ರೇರೇಪಿಸಲ್ಪಡುವುದಿಲ್ಲ, ಕಾರ್ಯ ಕೋರ್‌ಗಳ ನಡುವಿನ ಅಂತರದಲ್ಲಿ ಆದ್ಯತೆ `IORING_OP_MSG_RING` ಶೂನ್ಯ-ಹ್ಯಾಂಡಲ್ ಹಸ್ತಾಂತರ, ಸಾಮಾನ್ಯ ಥ್ರೆಡ್‌ಗಳು `eventfd`‌ಗೆ ಮರಳುತ್ತವೆ.
- ಅಸಿಂಕ್ರೋನಸ್ ರದ್ದತಿ ಮತ್ತು ಪೋರಾ ರಿಕಲ್ಯಾಮೇಶನ್: `OpFuture` ಇನ್-ಫ್ಲೈಟ್ ಸ್ಥಿತಿಯಲ್ಲಿ ತಿರಸ್ಕರಿಸಲ್ಪಟ್ಟಾಗ ಬಫರ್ ಮಾಲಿಕತ್ವವನ್ನು ಸ್ಲಾಟ್ ಸಂದರ್ಭಕ್ಕೆ ಹಸ್ತಾಂತರಿಸಿ ಅಸಿಂಕ್ರೋನಸ್ ರದ್ದತಿಯನ್ನು ಕ್ಯೂ ಮಾಡುತ್ತದೆ, ಕರ್ನಲ್ ವಿಳಂಬ ಮರಳಿದ ನಂತರ ಬಫರ್, ಬಫರ್ ಲೂಪ್ ಉಡಾವಿ ಖಂಡ ಅಥವಾ ಹೊಸ ಸ್ವೀಕರಣಾ ವಿವರಣಾಂಕವನ್ನು ಸ್ವಲ್ಪ ಮಾಡುತ್ತದೆ.
- ಒಂದೇ ಸಬ್‌ಮಿಟ್ ಕಾಯುವಿಕೆ: ವೇಕ್-ಪಲ್ ಇಂಕ್ವೈರಿ ಮತ್ತು ಸ್ಟೇಜ್‌ಡ್ ಸಬ್‌ಮಿಟ್ ಒಂದೇ `submit_and_wait(1, ...)` ಮೂಲಕ ಕರ್ನಲ್‌ಗೆ ಪ್ರವೇಶಿಸುತ್ತವೆ; ಕಾಯುವ ರೌಂಡ್ ಈಗ ಸಬ್‌ಮಿಟ್‌ಗೆ ಹೆಚ್ಚುವರಿ ಸಿಸ್ಟಮ್ ಕಾಲ್ ಒಂದನ್ನು ಪಾವತಿಸುವುದಿಲ್ಲ.
- ಅಮೂರ್ತ ಬಫರ್ ಪುನರ್‌ಬಳಕೆ: ಸ್ವಿಫತ ಪಾತ್ ಆಪನ್ ಮತ್ತು ಸಣ್ಣ ಸ್ಕೆಟರ್-ಗ್ಯಾಥರ್ ಡ್ರೈವರ್‌ನ ಒಳಗಿನ `ScratchPool` ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತವೆ; ಪಾತ್ ಬಫರ್ ಮತ್ತು `iovec` ಟೇಬಲ್ ರೌಂಡ್‌ಗಳಲ್ಲಿ ಪುನರ್‌ಬಳಕೆಯಾಗುತ್ತವೆ, ಸುಸ್ಥಿತಿಯಲ್ಲಿ ರಿಸರ್ವ್ ಮಿತಿ ಪ್ರಕಾರ ಥ್ರಾಟಲ್‌ಡ್ ರಿಕ್ಲೇಮ್ ಮಾಡಲಾಗುತ್ತದೆ.
- ಒಂದೇ ಸ್ಲಾಟ್ ಹುಡುಕಾಟ: ಪೂರ್ಣಗೊಳ್ಳುವಿಕೆ ಘಟನೆ ಒಂದೇ `get_checked_mut` ಮೂಲಕ ಜನರೇಶನ್ ಪರಿಶೀಲನೆ ಮತ್ತು ಸ್ಲಾಟ್ ಹಿಡುವಿಕೆ ಎರಡನ್ನೂ ಒಟ್ಟಿಗೆ ಮಾಡುತ್ತದೆ; ಬಿಡುಗಡೆ ಮಾಡಲಾದ ಅಥವಾ ಅವಮಾನವಾದ ಪೂರ್ಣಗೊಳ್ಳುವಿಕೆಗಳನ್ನು ನೇರವಾಗಿ ತ್ಯಜಿಸಲಾಗುತ್ತದೆ, ಟೇಬಲ್ ಮತ್ತೆ ಪರಿಶೀಲಿಸುವುದಿಲ್ಲ.
- ಸಿಂಕ್ರಾನಸ್ ಡಿಸ್ಟ್ರಕ್ಷನ್: `LinuxFile` ಮತ್ತು `LinuxSock` ಒಂದೇ ಕೋರ್ `Rc<OwnedFd>` ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತವೆ; ಪ್ರತಿ ನಡೆಯಿರುವ ಆಪರೇಶನ್ ಒಂದು ಕ್ಲೋನ್ ಹಿಡಿದಿರುತ್ತದೆ; `Drop` ಡೀಫಾಲ್ಟ್ `file_drop` / `sock_drop` ಮೂಲಕ ಕಾಲ್ ಮಾಡುವ ಥ್ರೆಡ್‌ನಲ್ಲಿ ಕ್ಯಾನ್ಸೆಲ್-ಸೇಫ್‌ವಾಗಿ ಬಿಡುಗಡೆ ಮಾಡಲಾಗುತ್ತದೆ, ಟಾಸ್ಕ್ ಕ್ಯೂ ಮಾಡುವುದಿಲ್ಲ.
- ಷರತ್ತುಬದ್ಧ ಸುಸ್ಥಿತಿ ರಿಕ್ಲೇಮ್: `has_dirty_reclaim` slab‌ನಲ್ಲಿ ರಿಕ್ಲೇಮ್ ಮಾಡಬಹುದಾದ ಪೇಜ್ ಕಾಣಿಸಿದಾಗ, ರಿಕ್ಲೇಮ್ ಹುಕ್ ನೋಂದಾಯಿಸಲ್ಪಟ್ಟಾಗ ಅಥವಾ ಸ್ಟೇಜ್‌ಡ್ ಬಫರ್ ರಿಸರ್ವ್ ಮಿತಿಯನ್ನು ದಾಟಿದಾಗ ಮಾತ್ರ ಸತ್ಯವಾಗುತ್ತದೆ; ಹೀಗಾಗಿ ಸ್ಪಿನ್ ಲೂಪ್ ಅನಂತ ಕಾಲ ಕಾಯಬಹುದು ಸ್ಪಿನ್ ಮಾಡದೆ.
- ಲಂಬ-ಸಮಾಂತರ ಫೀಚರ್ ಖಂಡಗಳು: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` ಪ್ರತಿಯೊಂದೂ ಸ್ವತಂತ್ರವಾಗಿ ಗೇಟೆಡ್ ಕಂಪೈಲ್; Linux ಹೊರತು ಪಡೆದ ಲಕ್ಷ್ಯಗಳು ಸಾಮಾನ್ಯವಾಗಿ ಕಂಪೈಲ್ ಆಗಬಹುದು, `LinuxError` ಮಾತ್ರ ಉಪಯೋಗಿಸಲಾಗುತ್ತದೆ.

## ಫೀಚರ್ ಗೇಟಿಂಗ್

| ಫೀಚರ್ ಹೆಸರು         | ಸಮೂಹ ಉಪಯೋಗ                    | ಹೊಸ ಸಾಮರ್ಥ್ಯ                                                                                                             |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ಡಿಫಾಲ್ಟ್ ಖಾಲಿ ಫೀಚರ್ | ಇಲ್ಲ                          | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                     |
| `net`               | ಇಲ್ಲ                          | ಖಾಲಿ ಗಣಿಬಡಿ ಫೈಲ್ ಸ್ಲಾಟ್ ನೋಟೆ, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                              |
| `tcp`               | `net`                         | `TcpDriver` ಕಾರ್ಯಗತಿ, ಬಫರ್ ಲೂಪ್ ಆಡಳಿತದ ಸ್ವೀಕರಣೆ (ಅಡ್ಡಿ `ENOBUFS` ಪುನಃ-ಸರಬರಾಜು ಸಹಿತ) ಮತ್ತು `SEND_ZC` ಶೂನ್ಯ-ಕಾಪಿ ಬರಹ ರಿಫಲ್ |
| `ktls`              | ಇಲ್ಲ (`tcp` ಜೊತೆ ಉಪಯೋಗಿಸಬೇಕು) | `SOL_TLS` / `TCP_ULP` ಕೀ ಸ್ಥಾಪನೆ ಮತ್ತು `AsKtlsFd`                                                                        |
| `udp`               | `net`                         | `UdpDriver` ಕಾರ್ಯಗತಿ, 64 ಪ್ಯಾಕ್ಟಿ ಬ್ಯಾಚ್ ಪೂರೈಕೆ/ಸ್ವೀಕರಣೆ, GSO/GRO ವಿಭಾಗ ಸಂಯೋಜನೆ ಮತ್ತು ಅ-ಅಡ್ಡತೆ ಬೇಡ್ ಅ-ಪ್ರದೇಶದ ಪಾಥ್       |
| `uds`               | `net`                         | `UdsDriver` ಕಾರ್ಯಗತಿ, `AF_UNIX` ಪಾಥ್ ಮತ್ತು ಅಬ್ಸ್ಟ್ರಾಕ್ಟ್ ಸಾಕೆಟ್ ಅಸಿಂಕ್ರೋನಸ್ ಸಂಪರ್ಕ ಸ್ಥಾಪನೆ/ಪೂರೈಕೆ/ಸ್ವೀಕರಣೆ               |
| `fs`                | ಇಲ್ಲ                          | `LinuxFile`, `FsDriver` ನಿರ್ದಿಷ್ಟ ಓದ/ಬರಹ, `O_DIRECT`, `fsync`/`fdatasync`, ಮುನ್ಸೂಚಿತ ಸಂದರ್ಭ ಮತ್ತು ಡೈರೆಕ್ಟರಿ ಆಡಳಿತ        |

`fs` ಮತ್ತು `tcp` ಎರಡೂ ಉಪಯೋಗಿಸಿದಾಗ, `LinuxDriver` ಸಹ `SendFileDriver` ಕಾರ್ಯಗತಗೊಳಿಸಿ, ಪೈಪ್ ಪೂಲ್ ಮೂಲಕ `splice` ಮೂಲಕ ಫೈಲ್-ಮತ್ತು-ಸಾಕೆಟ್ ಶೂನ್ಯ-ಕಾಪಿ ಸಾರಾಂಶವನ್ನು ಪೂರ್ಣಗೊಳಿಸುತ್ತದೆ.

## ಫೈಲ್ ವಿನ್ಯಾಸ

- `src/lib.rs`: ಮಾಡ್ಯೂಲ್ ವಿಂಗಡಣೆ, ಫೀಚರ್ ಗೇಟಿಂಗ್ ಮತ್ತು ಕ್ರೇಟ್ ಬೆಲೆ ಸಾರ್ವಜನಿಕ ಉಪಯೋಗ.
- `src/error.rs`: `LinuxError` ಮತ್ತು `io::Error` ಆಯ್ಕೆ ಪರಿವರ್ತನೆ.
- `src/topo.rs`: `LinuxTopo` ಟೋಪಾಲಜಿ ವಿಶ್ಲೇಷಣೆ (cgroup/cpuset ಮಿತಿಗಳನ್ನು ಪಾಲಿಸುತ್ತದೆ) ಮತ್ತು `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` ಕರ್ನಲ್ ಖಂಡಗಳು, ಸ್ಥಿರಾಂಕಗಳು, `op_code` ಮತ್ತು ಸಿಸ್ಟಂ ಕಾಲ್ ವಿನ್ಯಾಸ.
- `src/uring/ring.rs`: ಲೂಪ್ ಪೆನೇಟ್ ಮಾಪನೆ, ಸಬ್ಮಿಶನ್ ಮತ್ತು ಕಂಪ್ಲೀಷನ್ ಕರ್ಸರ್ ಸರಪರಿಣಾಮ.
- `src/uring/mod.rs`: `LinuxPlatform` ಮತ್ತು `LinuxDriver` ಘಟನೆ ಲೂಪ್ ಕಾರ್ಯಗತಿ.
- `src/wake.rs`: ಆಟಮಿಕ್ ಅಲ್ಯಾರ್ಟ್ ಫ್ಲ್ಯಾಗ್, `eventfd` ಮತ್ತು ಮೆಸೇಜ್ ಲೂಪ್ ಎವೇಕ್ ಕಾರ್ಯಗತಿ `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` ರದ್ದತಿ ರಿಕಲ್ಯಾಮೇಶನ್ ಸ್ಥಿತಿ ಯಂತ್ರ ಮತ್ತು ಸಮಯ ಮಿತಿ ಪ್ರಿಮಿಟಿವ್‌ಗಳು.
- `src/net.rs`: ಖಾಲಿ ಗಣಿಬಡಿ ಫೈಲ್ ಸ್ಲಾಟ್, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ಮತ್ತು `NetDriver`.
- `src/bufring.rs`: ಕರ್ನಲ್ ನೋಂದಾಯಿತ ಬಫರ್ ಲೂಪ್ `PbufRing` ಮತ್ತು ಸ್ಲಾಟ್ ರಿಕಲ್ಯಾಮೇಶನ್.
- `src/tcp.rs`: `TcpDriver`, ವೆಕ್ಟರ್ ಪೂರೈಕೆ/ಸ್ವೀಕರಣೆ ಮತ್ತು `MSG_FASTOPEN` ಸಂಪರ್ಕ ಸ್ಥಾಪನೆ.
- `src/tcp_zc.rs`: ಆಡಳಿತದ ಸ್ವೀಕರಣೆ, ಬಫರ್ ಲೂಪ್ `ENOBUFS` ಸ್ವ-ಸರಿಪಡಿಕೆ ಮತ್ತು `SEND_ZC` ಶೂನ್ಯ-ಕಾಪಿ ಪೂರೈಕೆ.
- `src/ktls.rs`: `SOL_TLS` ಕೀ ಖಂಡಗಳು ಮತ್ತು `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO ನಿಯಂತ್ರಣ ಸಂದೇಶ ಕೋಡಿಂಗ್/ಡಿಕೋಡಿಂಗ್ ಮತ್ತು ಲಭ್ಯವಿಲ್ಲದ ಕರ್ನಲ್ ಸ್ವಯಂ ರಿಫಲ್.
- `src/uds.rs`: `UdsDriver` ಮತ್ತು ಪೋರಾ ಸಂಪರ್ಕ ಸ್ವೀಕರಣಾ ವಿವರಣಾಂಕ ರಿಕಲ್ಯಾಮೇಶನ್.
- `src/fs.rs`: `LinuxFile` ಮತ್ತು `FsDriver` ಪೂರ್ಣ ಅಸಿಂಕ್ರೋನಸ್ ಫೈಲ್, ಡೈರೆಕ್ಟರಿ ಮತ್ತು ಸಮನ್ವಯ ಪ್ರಿಮಿಟಿವ್‌ಗಳು.
- `src/splice.rs`: ಪೈಪ್ ಪೂಲ್ ಆಡಳಿತ ಮತ್ತು `SendFileDriver`.
- `examples/wake_cancel.rs`: ಥ್ರೆಡ್-ಅಂತರ ಎವೇಕ್, ಅಸಿಂಕ್ರೋನಸ್ ಖಾಲಿ ಕ್ರಿಯೆ ಮತ್ತು ಸಮಯ ಮಿತಿ ಬಫರ್ ವಾಪಾತಿ ಪ್ರದರ್ಶನ.

## ಉಪಯೋಗ ಮತ್ತು ಅಂತರಮುಖ

ಕೆಳಗಿನ ಸಂಪೂರ್ಣ ಚಾಲನೆ ಉದಾಹರಣೆ `examples/wake_cancel.rs`‌ಗೆ ಅನುರೂಪ:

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

### ಮೂಲ ಡ್ರೈವರ್ ಮತ್ತು ಕೋರ್-ಅಂತರ ಎವೇಕ್

- `LinuxPlatform` `Platform` ಕಾರ್ಯಗತಗೊಳಿಸಿದೆ, `new_driver` ಮೂಲಕ ವರ್ತಮಾನ ಥ್ರೆಡ್‌ಗೆ ಜೋಡಿಸಿದ `Rc<LinuxDriver>` ಮತ್ತು ಥ್ರೆಡ್-ಅಂತರ ಹಂಚಿಕೆ ಅಸಾಧ್ಯ `LinuxWake` ಸೃಷ್ಟಿಸುತ್ತದೆ.
- `LinuxDriver` `IoDriver` ಅನ್ನು ಅನುಸರಿಸುತ್ತದೆ (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ಮತ್ತು `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ಹಾಗೂ ಸ್ಥಿತಿ ಅಧ್ಯಯನ ಮಾರ್ಗಗಳನ್ನು (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ಒದಗಿಸುತ್ತದೆ.
- `LinuxWake` `RemoteWake` ಕಾರ್ಯಗತಗೊಳಿಸಿದೆ, `wake` ಸಾಮಾನ್ಯ ಥ್ರೆಡ್‌ಗಳಿಗೆ, `wake_from_core` ಕರೆಯುವ ಥ್ರೆಡ್ ಡ್ರೈವರ್ ಹೊಂದಿದ್ದಾಗ ಆದ್ಯತೆ ಮೆಸೇಜ್ ಲೂಪ್ ನೇರ ಹಸ್ತಾಂತರ ಮೂಲಕ.
- `op_code` ಅಂತರಂಗ ಪ್ರೋಬ್‌ಗಳು ಉಪಯೋಗಿಸುವ `io_uring` ಅಪರೇಶನ್ ಕೋಡ್ ಸ್ಥಿರಾಂಕಗಳನ್ನು ಪ್ರಕಟಿಸುತ್ತದೆ.

### ಟೋಪಾಲಜಿ ಪತ್ತೆ ಮತ್ತು ಗಡಿಯಾರ

- `LinuxTopo` `Topology` ಕಾರ್ಯಗತಗೊಳಿಸಿದೆ, ವ್ಯವಸ್ಥೆ CPU, NUMA ನೋಡು, ಹೈಪರ್-ಥ್ರೆಡ್ ಗುಂಪು ಮತ್ತು cpuset/cgroup ಮಿತಿಗಳನ್ನು ಓದುತ್ತದೆ ಮತ್ತು ಕೋರ್ ಅಫಿನಿಟಿ ಬೈಂಡಿಂಗ್ ಒದಗಿಸುತ್ತದೆ.
- `LinuxClock` `Clock` ಕಾರ್ಯಗತಗೊಳಿಸಿದೆ, `mono_now_ns` ಸಂವೃತ ನ್ಯಾನೊಸೆಕೆಂಡ್ ಟೈಮ್‌ಸ್ಟ್ಯಾಂಪ್ ಅನ್ನು ಮರಳಿಸುತ್ತದೆ.
- `platform::IS_NATIVE` ವರ್ತಮಾನ ಕಟ್ಟುಮುಡಿ Linux ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ಗೆ ಮುಖ್ಯವಾಗಿದೆಯೇ ಎಂಬುದನ್ನು ಸೂಚಿಸುತ್ತದೆ.

### ಸಾಮಾನ್ಯ ಸಾಕೆಟ್ ಮತ್ತು ಗಣಿಬಡಿ ಫೈಲ್ ನೋಟೆ

`net` ಫೀಚರ್ ಉಪಯೋಗಿಸಲು ಬೇಕು.

- `UnboundSock` ನಿರ್ದಿಷ್ಟ `io_uring` ಲೂಪ್‌ಗೆ ಜೋಡಿಸದ ಕೆಳಹಂತದ ಸಾಕೆಟ್ ವಿವರಣಾಂಕವನ್ನು ಸುರಕ್ಷಿಡಿಸಿದೆ (`AsRawFd` ಮತ್ತು `AsFd` ಕಾರ್ಯಗತ, `domain` / `sock_type` ಪ್ರೋಟೋಕಾಲ್ ಪರಿವಾರ ಮತ್ತು ಪ್ರಕಾರದ ಪರಿಶೀಲನೆ), `sock_adopt` ಮೂಲಕ ಲಕ್ಷ್ಯ ಕೋರ್‌ಗೆ ಹೊರಳಿಸಬಹುದು.
- `LinuxSock` ಆಯ್ಕೆಯ ಗಣಿಬಡಿ ಫೈಲ್ ಸ್ಲಾಟ್ ಇಂಡೆಸ್ ಹೊಂದಿದೆ (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ಮಾಲಿಕತ್ವ ವಿಘಟನೆ ಸಮಯದಲ್ಲಿ ಸ್ಲಾಟ್ ಅನ್ನು ಸ್ವಯಂ ದಾಖಲೆ-ಮುಕ್ತಿ ಮಾಡಿ ವಿವರಣಾಂಕವನ್ನು ಮುಚ್ಚುತ್ತದೆ.
- `LinuxBufPool` ಮತ್ತು `LinuxManagedBuf` ಪೇಜ್ ಆರ್ನೆಲ್ ಆಡಳಿತದ ಸ್ವೀಕರಣಾ ಬಫರ್‌ಗಳನ್ನು ಒದಗಿಸುತ್ತವೆ; ಕರ್ನಲ್ ಬಫರ್ ಲೂಪ್ ನೋಂದಣಿ ಬೆಂಬಲ (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver` ಅನ್ನು ಅನುಸರಿಸುತ್ತದೆ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ಡೀಫಾಲ್ಟ್ `sock_drop`), ಮತ್ತು ನಿಗದಿತ ಫೈಲ್ ಟೇಬಲ್ ಅಧ್ಯಯನ ಮತ್ತು ಪಲ್ ಇಂಟರ್ಫೇಸ್‌ಗಳನ್ನು (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) ಒದಗಿಸುತ್ತದೆ.

### TCP ಸಾರಾಂಶ ಮತ್ತು ಕರ್ನಲ್ ಸಂಪದ್‌ವಿನ್ಯಾಸ

- `tcp` ಫೀಚರ್ ಉಪಯೋಗಿಸಿದ ನಂತರ, `LinuxDriver` `TcpDriver` ಕಾರ್ಯಗತಗೊಳಿಸಿದೆ, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO ಸಂಪರ್ಕ ಬೆಂಬಲ), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ಮತ್ತು `tcp_shutdown` ಸಹಿತ.
- `tcp` ಮತ್ತು `ktls` ಎರಡೂ ಉಪಯೋಗಿಸಿದಾಗ, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` ಸ್ಥಿರಾಂಕಗಳು ಮತ್ತು `TlsCryptoInfo` ಸರಣಿ ಖಂಡಗಳನ್ನು ಪ್ರಕಟಿಸಲಾಗುತ್ತದೆ, `LinuxSock` ಲಭ್ಯವಿರುವ `AsKtlsFd` ಕಾರ್ಯಗತಿ ಮೂಲಕ ಕರ್ನಲ್‌ಗೆ ಸ್ವೀಕರಣ/ಪೂರೈಕೆ ಕೀಗಳನ್ನು ನಿರೂಪಿಸಲು ಅನುಮತಿಸುತ್ತದೆ.

### UDP ಬ್ಯಾಚ್ ಮತ್ತು ವಿಭಾಗ ಸಂಯೋಜನೆ

`udp` ಫೀಚರ್ ಉಪಯೋಗಿಸಲು ಬೇಕು.

- `LinuxDriver` `UdpDriver` ಕಾರ್ಯಗತಗೊಳಿಸಿದೆ, ಸಮನ್ವಯ ಸಂರಚನೆ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ಅಸಿಂಕ್ರೋನಸ್ ಏಕ-ಪ್ಯಾಕ್ಟ್ ಮತ್ತು ಬ್ಯಾಚ್ ಪೂರೈಕೆ/ಸ್ವೀಕರಣೆ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ಹಾಗೂ ಅ-ಬ್ಲಾಕಿಂಗ್ ಫಾಸ್ಟ್-ಪಾತ್ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ಸಹಿತ.
- ಏಕ-ಬ್ಯಾಚ್ ಮಿತಿ 64 ಡೇಟಾಗ್ರಾಮ್‌ಗಳು, GSO ಏಕ-ಪ್ಯಾಕ್ಟಿ ಲೋಡ್ ಮಿತಿ ಪ್ರೋಟೋಕಾಲ್ ಪರಿವಾರದ ಆಧಾರದ ಮೇಲೆ IPv4 65507 ಬೈಟ್ / ನೇಟೀವ್ IPv6 65487 ಬೈಟ್ಗೆ ಕೇಂದ್ರೀಕರಿಸಿದೆ (`gso_max_seg` ಪ್ರೋಬ್ ವಿಫಲ ಅಥವಾ ಡೀಗ್ರೇಡ್ ನಂತರ 1 ಮರಳಿಸುತ್ತದೆ); ಕರ್ನಲ್ `UDP_SEGMENT` ಬೆಂಬಲಿಸದ ಅಥವಾ ಮಿತಿ-ಮೀರಿ ದೋಷ ಕಾಣಿಸಿದಾಗ ಸ್ವಯಂ ವಿಭಜಿಸಿ ಅಥವಾ `sendmmsg` ಪಾಥ್‌ಗೆ ಬದಲಿಸಿ ಪೂರೈಸುತ್ತದೆ.

### Unix ಡೊಮೇನ್ ಸಾಕೆಟ್

`uds` ಫೀಚರ್ ಉಪಯೋಗಿಸಲು ಬೇಕು.

- `LinuxDriver` `UdsDriver` ಕಾರ್ಯಗತಗೊಳಿಸಿದೆ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ಮತ್ತು `uds_shutdown` ಒದಗಿಸುತ್ತದೆ, ಪಾಥ್ ಮತ್ತು ಅಬ್ಸ್ಟ್ರಾಕ್ಟ್ ನ್ಯಾಮ್‌ಸ್ಪೇಸ್ ಸಾಕೆಟ್‌ಗಳನ್ನು ಬೆಂಬಲಿಸುತ್ತದೆ.

### ಫೈಲ್ ಕಾರ್ಯಗಳು ಮತ್ತು ಶೂನ್ಯ-ಕಾಪಿ ಸಾರಾಂಶ

- `fs` ಫೀಚರ್ ಪ್ರಾರಂಭಿಸಿದ ನಂತರ `LinuxFile` ಅನ್ನು (`raw_fd` ಮತ್ತು `AsRawFd`) ಎಕ್ಸ್‌ಪೋರ್ಟ್ ಮಾಡಲಾಗುತ್ತದೆ, `LinuxDriver` `FsDriver` ಅನ್ನು ಅನುಸರಿಸುತ್ತದೆ, `direct_supported` ಪ್ರೊಬ್, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ಮತ್ತು `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ಮೂಲಕ), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ಡೀಫಾಲ್ಟ್ `file_drop`, ಮತ್ತು `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ಒದಗಿಸುತ್ತದೆ.
- `fs` ಮತ್ತು `tcp` ಎರಡೂ ಉಪಯೋಗಿಸಿದಾಗ, `LinuxDriver` `SendFileDriver::send_file_raw` ಕಾರ್ಯಗತಗೊಳಿಸಿದೆ, ಕಾಶ್ ಕೋರ್-ನಾಡು ಸರಳ ಪೈಪ್‌ಗಳನ್ನು ಕ್ಯಾಶ್ ಮಾಡಿ `splice` ಮೂಲಕ ಫೈಲ್ ಪ್ರದೇಶವನ್ನು ಸ್ಟ್ರೀಮಿಂಗ್ ಸಾಕೆಟ್‌ಗೆ ಅಸಿಂಕ್ರೋನಸ್‌ವಾಗಿ ಸಾರಾಂಶ ಮಾಡುತ್ತದೆ.

### Linux ಹೊರತು ಪಡೆದ ಖಚ್ಚರ-ಕಟ್ಟುಮುಡಿ

Linux ಹೊರತು ಪಡೆದ ಲಕ್ಷ್ಯಗಳಲ್ಲಿ ಡ್ರೈವರ್, ನೆಟ್‌ವರ್ಕ್ ಮತ್ತು ಫೈಲ್ ಪೆಂಡಿಗಳನ್ನು ಪ್ರಕಟಿಸುವುದಿಲ್ಲ, `LinuxError` ಮತ್ತು `From<LinuxError> for io::Error` ಮಾತ್ರ ಕಾಪಿಡಿಕೊಳ್ಳಲಾಗುತ್ತದೆ, ಉನ್ನತ ಸ್ತರ ವರ್ಕಸ್ಪೇಸ್ macOS, Windows ಇತ್ಯಾದಿ ಪರಿಸ್ಥಿತಿಗಳಲ್ಲಿ ಖಚ್ಚರ-ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಕಟ್ಟುಮುಡಿ ಮತ್ತು ಪರಿಶೀಲನೆ ಪೂರ್ಣಗೊಳಿಸಲು ಅನುಮತಿಸುತ್ತದೆ.
