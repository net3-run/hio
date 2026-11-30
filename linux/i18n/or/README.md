[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio ରନ୍‌ଟାଇମ୍‌ର ଲିନୁକ୍ସ ବିକେଣ୍ଡ୍, `io_uring` ମୂଳ କର୍ଣେଲ୍ ଇଣ୍ଟରଫେସ୍ ଉପରେ ସିଧାସଳଖ ଅଧିଷ୍ଠିତ, ଏକ-କୋର୍ର ଏକ୍ସେକ୍ୟୁସନ୍ ଲୁପ୍‌କୁ ଟପୋଲୋଜି ପ୍ରବେଦନ, ମିଶ୍ରଣ ଉଇକ୍ଅପ୍, ଫିକ୍ସଡ୍ ଫାଇଲ୍ ସ୍ଲଟ୍, TCP, କର୍ଣେଲ୍ TLS, UDP ବ୍ୟାଚ୍ ହାଣ୍ଡଲିଂ ଓ ସେଗମେଣ୍ଟ ଆଗ୍ରିଗେସନ୍, Unix ଡୋମେନ୍ ସୋକେଟ୍ ଏବଂ ଫାଇଲ୍ ଆସିଙ୍କ୍ରୋନସ୍ ପ୍ରାଇମିଟିଭ୍ ପ୍ରଦାନ କରେ।

ପୂର୍ଣ୍ଣ କର୍ଣେଲ୍ ଅନୁରୋଧ ରିଟର୍ଣ୍ ପୂର୍ବରୁ ବଫର ଓ ଡେସ୍କ୍ରିପ୍ଟର ସ୍ଥିତି ଧରି ରଖେ, ସାଧାରଣ ସିଷ୍ଟମ୍ ଥ୍ରେଡ୍ କୌଣସି ରିଂକୁ ଅଧିକୃତ ନୁହେଁ। `hio_linux` ରିଂ ଇନ୍ଷ୍ଟାନ୍ସ, ଇନ-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ୍ ଏବଂ ବଫର ପୁଲକୁ ଏକାଠି ଓକ୍ସର୍ କୋରେ ଫିକ୍ସ କରେ, କେବଳ କ୍ରସ୍-ଥ୍ରେଡ୍ ସେୟାର୍ଡ ଉଇକ୍ଅପ୍ ହ୍ୟାଣ୍ଡଲ୍ `LinuxWake` ହିଁ ଅନ୍ୟ ଥ୍ରେଡ୍‌ରେ ସେୟାର୍ ହୁଏ; ଉଇକ୍ଅପ୍ ପ୍ରାଥମିକତା ସେୟାର୍ଡ ଆଟୋମିକ୍ ଆୱେ ଫ୍ଲାଗ୍ ଆଡେ ଯାଏ, ସମାନ ପ୍ରକ୍ରିୟାର ଓକ୍ସର୍ କୋର ସିଧା ଆମ୍ୱେଜିଜ୍ ରିଂ ଦ୍ୱାରା କମ୍ପ୍ଲିସନ୍ ଇଭେଣ୍ଟ ପ୍ରଦାନ କରିପାରେ।

## ମୂଳ ଗୁଣ

- ଶୂନ୍ୟ ଏନକ୍ୟାପ୍ସୁଲେସନ୍ କର୍ଣେଲ୍ ଇଣ୍ଟରଫେସ୍: ସବମିସନ୍ କ୍ୟୁ ଇଣ୍ଟ୍ରି, କମ୍ପ୍ଲିସନ୍ କ୍ୟୁ ଇଣ୍ଟ୍ରି ଏବଂ ସେୟାର୍ଡ ରିଂ ହେଡ୍ କର୍ଣେଲ୍ ABI ଅନୁଯାୟୀ ପ୍ରତ୍ୟେକ ବାଇଟ୍‌ରେ ମ୍ୟାପ୍ ହୁଏ, କମ୍ପାଇଲ୍-ଟାଇମ୍ ସାଇଜ୍ ଓ ଅଫ୍ସେଟ୍ ଆସର୍ସନ୍ ଦ୍ୱାରା ପ୍ରମାଣିତ, ତୃତୀୟ ପାର୍ଟି ଏନକ୍ୟାପ୍ସୁଲେସନ୍ ଲାଇବ୍ରେରୀ ନହୋଇ।
- ସ୍ତରୀକୃତ ଫିଚର୍ ନିଗୋସିଏସନ୍: ରିଂ ଇନିଶିଆଲାଇଜେସନ୍ କର୍ଣେଲ୍ ଭର୍ସନ୍ ସମର୍ଥନ ମାତ୍ରା ଅନୁଯାୟୀ `EINVAL` ଫ୍ଲାଗ୍‌ରେ ଫଲବ୍ୟାକ୍ କରେ, ଅପରେସନ୍ କୋଡ୍ ପ୍ରବେଦନ ଓ ରିଂ ଡେସ୍କ୍ରିପ୍ଟର ନିଷ୍ଠାନ୍ତର ଯଥାସମ୍ଭବ ଉଦ୍ଧାପିତ ଏବଂ ଅଭାବରେ ଜେନେରିକ୍ ପାଥ୍‌କୁ ଫଲବ୍ୟାକ୍।
- ମିଶ୍ରଣ କ୍ରସ୍-କୋର୍ର ଉଇକ୍ଅପ୍: `LinuxWake` ଆୱେ ଫ୍ଲାଗ୍, `eventfd` ଓ ଟାର୍ଗେଟ୍ ରିଂ ଡେସ୍କ୍ରିପ୍ଟର ଧରି ରଖେ; ଟାର୍ଗେଟ୍ କୋର୍ର ନିଦ୍ରିତ ନଥିଲେ ସିଷ୍ଟମ୍ କଲ୍ ଟ୍ରିଗର ହୁଏ ନାହିଁ, କ୍ରସ୍-ୱୋକର୍ କୋର୍ର ପ୍ରାଥମିକତା `IORING_OP_MSG_RING` ଶୂନ୍ୟ-ହ୍ୟାଣ୍ଡଲ୍ ଡେଲିଭରୀ ଆଡେ ଯାଏ, ସାଧାରଣ ଥ୍ରେଡ୍ `eventfd` କୁ ଫଲବ୍ୟାକ୍ କରେ।
- ଆସିଙ୍କ୍ରୋନସ୍ କ୍ୟାନ୍ସେଲେସନ୍ ଓ ଅର୍ଫନ ରିକ୍ଲେମେସନ୍: `OpFuture` ଇନ-ଫ୍ଲାଇଟ୍ ଅବସ୍ଥାରେ ଧ୍ରିପ୍ ହେଲେ ବଫର ଅଧିକାରକୁ ସ୍ଲଟ୍ କଣ୍ଟେକ୍ସଟ୍‌କୁ ସଂକ୍ରାନ୍ତ କରେ ଏବଂ ଆସିଙ୍କ୍ରୋନସ୍ କ୍ୟାନ୍ସେଲେସନ୍ କ୍ୟୁ ହୁଏ, କର୍ଣେଲ୍ ଡିଲେୟ୍ଡ ରିଟର୍ଣ୍ ପରେ ବଫର, ବଫର ରିଂ ଭୂକ୍ତି ବା ନୂତନ ରିସିଭ୍ ଡେସ୍କ୍ରିପ୍ଟର ମୁକ୍ତ ହୁଏ।
- ଗୋଥରା ସବମିଟ୍ ଅପେକ୍ଷା: ଚତୁରଙ୍ଗୀକରଣ ପୋଲିଂ ଓ ଅନ୍ତରାଳ ସବମିଟ୍ ଗୋଟିଏ `submit_and_wait(1, ...)` ଦ୍ୱାରା କର୍ନେଲ୍‌କୁ ପ୍ରବେଶ କରେ, ଅପେକ୍ଷା ଚକ୍ରରେ ସବମିଟ୍ ପାଇଁ ଅତିରିକ୍ତ ସିଷ୍ଟମ୍ କଲ୍ ଆଉ ଦିଆ ନଯାଏ।
- ସ୍ଥାୟୀକୃତ ବଫର ପୁନର୍ବ୍ୟବହାର: ଛୋଟ ପଥ ଓପେନ୍ ଓ ଛୋଟ ସ୍କାଟର-ଗାଦର ଡ୍ରାଇଭର ମଧ୍ୟରେ ଥିବା `ScratchPool` ସହଭାଗ କରନ୍ତି, ପଥ ବଫର ଓ `iovec` ଟେବୁଲ୍ ଚକ୍ର ଅନୁସାରେ ପୁନର୍ବ୍ୟବହୃତ ହୁଏ, ନିଷ୍କ୍ରିୟ ଅବସ୍ଥାରେ ସର୍ବାଧିକ ସୀମା ଅନୁସାରେ ଥ୍ରୋଟଲ୍‌ରେ ପୁନଃପ୍ରାପ୍ତ କରାଯାଏ।
- ଗୋଥରା ସ୍ଲଟ୍ ଚୟାପାତ: ସମ୍ପୂର୍ଣ୍ଣ ସଂକେତ ଗୋଥରା `get_checked_mut` ମାଧ୍ୟମରେ ଜେନେରେସନ୍ ମଠପାଇଁ ଓ ସ୍ଲଟ୍ ପ୍ରାପ୍ତ କରେ, ମୁକ୍ତ କିମ୍ବା ସମୟସୀମା ଉପରି ସମ୍ପୂର୍ଣ୍ଣ ସଂକେତ ସିଧାସଳଖ ଫିଙ୍ଗାଯାଏ, ପୁନର୍ବାର ଟେବୁଲ୍ ପରୀକ୍ଷା ନହୁଏ।
- ସମକାଳୀନ ବିନଶ୍ୱ: `LinuxFile` ଓ `LinuxSock` ଗୋଟିଏ ନିର୍ଦ୍ଦିଷ୍ଟ-କୋର୍ `Rc<OwnedFd>` ସହଭାଗ କରନ୍ତି, ପ୍ରଗତିଶୀଳ କାର୍ଯ୍ୟ ପ୍ରତ୍ୟେକ କ୍ଲୋନ୍ ଧରି ରଖେ; `Drop` ଡିଫଲ୍ଟ `file_drop` / `sock_drop` ମାଧ୍ୟମରେ କଲିଂ ଥ୍ରେଡ୍‌ରେ କାନ୍ସେଲ୍-ସେଫ୍‌ ଭାବରେ ମୁକ୍ତ କରେ, ତାସ୍କ୍ ଉତ୍କ୍ରମ୍ ନକରେ।
- ସର୍ତ୍ତାନ୍ବିତ ନିଷ୍କ୍ରିୟ ପୁନଃପ୍ରାପ୍ତି: `has_dirty_reclaim` କେବଳ slab ରେ ପୁନଃପ୍ରାପ୍ତ ପେଜ୍ ଦେଖାଯାଏ, ପୁନଃପ୍ରାପ୍ତି ହୁକ୍ ରେଜିଷ୍ଟର ହୋଇଛି କିମ୍ବା ଅନ୍ତରାଳ ବଫର ସର୍ବାଧିକ ସୀମା ପାର କରିଥିଲେ ସତ୍ୟ କରାଯାଏ, ତେଣୁ ଶୂନ୍ୟ ଚକ୍ର ଅସୀମ କାଳ ପାଇଁ ଅବରୋଧ କରାଇପାରେ ଯେଉଁଥିରେ ଶୂନ୍ୟ ଚକ୍ର ନହୁଏ।
- ଓର୍ଥୋଗୋନାଲ୍ ଫିଚର୍ ଛେଦ: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` ପ୍ରତ୍ୟେକ ସ୍ୱାଧୀନ ଗେଟେଡ୍ କମ୍ପାଇଲେସନ୍; ନନ-ଲିନୁକ୍ସ ଟାର୍ଗେଟ୍ ସାଧାରଣତଃ କମ୍ପାଇଲ୍ ହୁଏ, କେବଳ `LinuxError` ଏକ୍ସପୋର୍ଟ ହୁଏ।

## ଫିଚର୍ ଗେଟ୍

| ଫିଚର୍ ନାମ         | ସହ-ଉଦ୍ଧାପିତ                              | ନୂତନ କ୍ଷମତା                                                                                                                 |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ଡିଫଲ୍ଟ ଖାଲି ଫିଚର୍ | ନାହିଁ                                    | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                        |
| `net`             | ନାହିଁ                                    | ସ୍ପାର୍ସ ଫିକ୍ସଡ୍ ଫାଇଲ୍ ସ୍ଲଟ୍ ଟେବଲ୍, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                            |
| `tcp`             | `net`                                    | `TcpDriver` ଅମଲ, ବଫର ରିଂ ପରିଚାଳିତ ରିସିଭ୍ (`ENOBUFS` ପୁନଃସ୍ଥାପନ ସହିତ) ଏବଂ `SEND_ZC` ଶୂନ୍ୟ-କପ୍ଇ ଲେଖ ଫଲବ୍ୟାକ୍                  |
| `ktls`            | ନାହିଁ (`tcp` ସହ ସମନ୍ୱୟରୁ ଓଦ୍ଧାପିତ ଦରକାର) | `SOL_TLS` / `TCP_ULP` କି ଅିନଷ୍ଠାନ୍ତର ଏବଂ `AsKtlsFd`                                                                         |
| `udp`             | `net`                                    | `UdpDriver` ଅମଲ, 64-ପ୍ୟାକେଟ୍ ବ୍ୟାଚ୍ ପ୍ରସ୍ତାବନ/ପ୍ରାପ୍ତନ, GSO/GRO ସେଗମେଣ୍ଟ ଆଗ୍ରିଗେସନ୍ ଏବଂ ନନ-ବ୍ଲୋକିଂ ବର୍ସ୍ଟ୍ ଫାଷ୍ଟ-ପାଥ୍       |
| `uds`             | `net`                                    | `UdsDriver` ଅମଲ, `AF_UNIX` ପାଥ୍ ଏବଂ ଅଭୂକ୍ତି ସୋକେଟ୍ ଆସିଙ୍କ୍ରୋନସ୍ ଜଣ୍ଡେସନ୍/ପ୍ରସ୍ତାବନ                                          |
| `fs`              | ନାହିଁ                                    | `LinuxFile`, `FsDriver` ନିର୍ଦ୍ଦିଷ୍ଟ-ବିନ୍ଦୁ ପଢ଼ା/ଲେଖା, `O_DIRECT`, `fsync`/`fdatasync`, ପ୍ରିଅଲୋକେସନ୍ ଏବଂ ଡିରେକ୍ଟୋରୀ ପରିଚାଳନା |

`fs` ଓ `tcp` ଏକସାଙ୍ଗେ ଓଦ୍ଧାପିତ ହେଲେ, `LinuxDriver` ଅତିରିକ୍ତ ଭାବରେ `SendFileDriver` ଅମଲ କରେ, ପାଇପ୍ ପୁଲ୍ ଦ୍ୱାରା `splice` ମାଧ୍ୟମରେ ଫାଇଲ୍-ରୁ-ସୋକେଟ୍ ଶୂନ୍ୟ-କପ୍ଇ ପ୍ରାବହନ ସମ୍ପୂର୍ଣ୍ଣ କରେ।

## ଫାଇଲ୍ ବିନ୍ୟାସ

- `src/lib.rs`: ମଡ୍ୟୁଲ୍ ସଂଗଠନ, ଫିଚର୍ ଗେଟ୍ ଏବଂ କ୍ରେଟ୍ ମୂଳ ପୁବ୍ଲିକ୍ ଏକ୍ସପୋର୍ଟ।
- `src/error.rs`: `LinuxError` ଏବଂ `io::Error` କୁ ପରିବର୍ତ୍ତନ।
- `src/topo.rs`: `LinuxTopo` ଟପୋଲୋଜି ବିଶ୍ଳେଷଣ (cgroup/cpuset କ୍ୱୋଟା ପାଳନ କରେ) ଏବଂ `LinuxClock`।
- `src/uring/abi.rs`: `io_uring` କର୍ଣେଲ୍ ଷ୍ଟ୍ରକ୍ଚର, ଟନ୍ତାନ୍ତ୍ର, `op_code` ଏବଂ ସିଷ୍ଟମ୍ କଲ୍ ଏନକ୍ୟାପ୍ସୁଲେସନ୍।
- `src/uring/ring.rs`: ରିଂ ମେମୋରୀ ମ୍ୟାପିଂ, ସବମିସନ୍ ଓ କମ୍ପ୍ଲିସନ୍ କର୍ସର ଆଗ୍ରେସନ୍।
- `src/uring/mod.rs`: `LinuxPlatform` ଏବଂ `LinuxDriver` ଇଭେଣ୍ଟ ଲୁପ୍ ଅମଲ।
- `src/wake.rs`: ଆଟୋମିକ୍ ଆୱେ ଫ୍ଲାଗ୍, `eventfd` ଏବଂ ଆମ୍ୱେଜିଜ୍ ରିଂ ଉଇକ୍ଅପ୍ ଅମଲ `LinuxWake`।
- `src/cancel.rs`: `UringOp`, `OpFuture` କ୍ୟାନ୍ସେଲେସନ୍-ରିକ୍ଲେମେସନ୍ ଷ୍ଟେଟ୍ ମେସିନ୍ ଏବଂ ଟାଇମ୍ଆଉଟ୍ ପ୍ରାଇମିଟିଭ୍।
- `src/net.rs`: ସ୍ପାର୍ସ ଫିକ୍ସଡ୍ ଫାଇଲ୍ ସ୍ଲଟ୍, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ଏବଂ `NetDriver`।
- `src/bufring.rs`: କର୍ଣେଲ୍ ନିଷ୍ଠିତ ବଫର ରିଂ `PbufRing` ଏବଂ ସ୍ଲଟ୍ ରିକ୍ଲେମେସନ୍।
- `src/tcp.rs`: `TcpDriver`, ଭେକ୍ଟର ସେଣ୍ଡ/ରିସିଭ୍ ଏବଂ `MSG_FASTOPEN` ଜଣ୍ଡେସନ୍।
- `src/tcp_zc.rs`: ପରିଚାଳିତ ରିସିଭ୍, ବଫର ରିଂ `ENOBUFS` ସ୍ୱୟଂ-ସଂପୂର୍ଣ୍ଣ ଓ `SEND_ZC` ଶୂନ୍ୟ-କପ୍ଇ ପ୍ରସ୍ତାବନ।
- `src/ktls.rs`: `SOL_TLS` କି ଷ୍ଟ୍ରକ୍ଚର ଏବଂ `install_ktls_key`।
- `src/udp.rs`: `UdpDriver`, GSO/GRO କଣ୍ଟ୍ରୋଲ୍ ମେସେଜ୍ ଇନକୋଡିଂ/ଡିକୋଡିଂ ଏବଂ ଅସମର୍ଥିତ କର୍ଣେଲ୍ ଅଟୋ-ଫଲବ୍ୟାକ୍।
- `src/uds.rs`: `UdsDriver` ଏବଂ ଅର୍ଫନ କନେକ୍ସନ୍ ରିସିଭ୍ ଡେସ୍କ୍ରିପ୍ଟର ରିକ୍ଲେମେସନ୍।
- `src/fs.rs`: `LinuxFile` ଏବଂ `FsDriver` ସମ୍ପୂର୍ଣ୍ଣ ଆସିଙ୍କ୍ରୋନସ୍ ଫାଇଲ୍, ଡିରେକ୍ଟୋରୀ ଓ ସିଙ୍କ୍ ପ୍ରାଇମିଟିଭ୍।
- `src/splice.rs`: ପାଇପ୍ ପୁଲ୍ ପରିଚାଳନା ଏବଂ `SendFileDriver`।
- `examples/wake_cancel.rs`: କ୍ରସ୍-ଥ୍ରେଡ୍ ଉଇକ୍ଅପ୍, ଆସିଙ୍କ୍ରୋନସ୍ ନୋ-ଅପ୍ ଓ ଟାଇମ୍ଆଉଟ୍ ବଫର ପ୍ରତିଛାଦନ ପ୍ରଦର୍ଶନ।

## ବ୍ୟବହାର ଓ ଇଣ୍ଟରଫେସ୍

ନିମ୍ନ ସମ୍ପୂର୍ଣ୍ଣ ଚାଲୁଥିବା ଉଦାହରଣଟି `examples/wake_cancel.rs` ସହିତ ସମ୍ପର୍କିତ:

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

### ମୂଳ ଡ୍ରାଇଭର ଓ କ୍ରସ୍-କୋର୍ର ଉଇକ୍ଅପ୍

- `LinuxPlatform` `Platform` ଅମଲ କରେ, `new_driver` ଦ୍ୱାରା ବର୍ତ୍ତମାନ ଥ୍ରେଡ୍‌ରେ ବାନ୍ଧିଥିବା `Rc<LinuxDriver>` ଏବଂ କ୍ରସ୍-ଥ୍ରେଡ୍ ପାସ-ହୋଇଥିବା `LinuxWake` ସୃଷ୍ଟି କରେ।
- `LinuxDriver` `IoDriver` ଲମ୍ବନ କରେ (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ଓ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ସହିତ ଅବସ୍ଥା ପର୍ଯ୍ୟବେକ୍ଷଣ ପଦ୍ଧତି (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ପ୍ରଦାନ କରେ।
- `LinuxWake` `RemoteWake` ଅମଲ କରେ, `wake` ସାଧାରଣ ଥ୍ରେଡ୍ ପାଇଁ, `wake_from_core` ଯେତେବେଳେ ଅଭିସ୍ଥା ଥ୍ରେଡ୍ ଡ୍ରାଇଭର ଧରିଛି ସେତେବେଳେ ପ୍ରାଥମିକତା ଆମ୍ୱେଜିଜ୍ ରିଂ ଡିରେକ୍ଟ ଡେଲିଭରୀ ଆଡେ ଯାଏ।
- `op_code` ଆଭ୍ୟନ୍ତରିକ ପ୍ରବେଦନ ଦ୍ୱାରା ବ୍ୟବହୃତ `io_uring` ଅପରେସନ୍ କୋଡ୍ ଟନ୍ତାନ୍ତ୍ର ଅବଲୋକନ କରେ।

### ଟପୋଲୋଜି ପ୍ରବେଦନ ଓ ଘଣ୍ଟା

- `LinuxTopo` `Topology` ଅମଲ କରେ, ସିଷ୍ଟମ୍ CPU, NUMA ନୋଡ୍, ହାଇପରଥ୍ରେଡ୍ ଗ୍ରୁପ୍ ଓ cpuset/cgroup ସୀମା ପଢ଼େ ଏବଂ କୋର ଆଫିନିଟି ବାନ୍ଧିବାର ପ୍ରଦାନ କରେ।
- `LinuxClock` `Clock` ଅମଲ କରେ, `mono_now_ns` ମୋନୋଟୋନିକ୍ ନାନୋସେକେଣ୍ଡ ଟାଇମ୍ଷ୍ଟାମ୍ପ ପ୍ରତ୍ୟାହାର କରେ।
- `platform::IS_NATIVE` ବର୍ତ୍ତମାନ ଗଞ୍ଜନଟି କି Linux ପ୍ଲାଟଫର୍ମକୁ ଟାର୍ଗେଟ୍ କରେ ତାହା ଦର୍ଶାଏ।

### ସାଧାରଣ ସୋକେଟ୍ ଓ ଫିକ୍ସଡ୍ ଫାଇଲ୍ ଟେବଲ୍

`net` ଫିଚର୍ ଓଦ୍ଧାପିତ ହେବା ଆବଶ୍ୟକ।

- `UnboundSock` ନିର୍ଦ୍ଦିଷ୍ଟ `io_uring` ରିଂ ସହିତ ବାନ୍ଧିତ ନଥିବା ମୂଳ ସୋକେଟ୍ ଡେସ୍କ୍ରିପ୍ଟରକୁ ଏନକ୍ୟାପ୍ସୁଲେଟ୍ କରେ (`AsRawFd` ଓ `AsFd` ଅମଲ କରେ, `domain` / `sock_type` ପ୍ରୋଟୋକଲ୍ ଫ୍ୟାମିଲି ଓ ପ୍ରକାର ଦର୍ଶାଏ), `sock_adopt` ଦ୍ୱାରା ଟାର୍ଗେଟ୍ କୋର୍କୁ ପରିବର୍ତ୍ତନ କରାଯାଇପାରେ।
- `LinuxSock` ବିକଳ୍ପ ଫିକ୍ସଡ୍ ଫାଇଲ୍ ସ୍ଲଟ୍ ଇଣ୍ଡେକ୍ସ ମାଉଣ୍ଟ୍ କରେ (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ଅଧିକାର ବିନାସ ସମୟରେ ସ୍ଲଟ୍ ଅଟୋମାଟିକ୍ ଅନ-ରେଜିଷ୍ଟର ଏବଂ ଡେସ୍କ୍ରିପ୍ଟର ବନ୍ଦ ହୁଏ।
- `LinuxBufPool` ଏବଂ `LinuxManagedBuf` ପେଜ୍ ଆରେନା ପରିଚାଳିତ ରିସିଭ୍ ବଫର ପ୍ରଦାନ କରେ; କର୍ଣେଲ୍ ବଫର ରିଂ ନିଷ୍ଠାନ୍ତର ସମର୍ଥନ କରେ (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)।
- `LinuxDriver` `NetDriver` ଲମ୍ବନ କରେ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ଡିଫଲ୍ଟ `sock_drop`), ଓ ନିର୍ଦ୍ଧାରିତ ଫାଇଲ୍ ଟେବୁଲ୍ ପର୍ଯ୍ୟବେକ୍ଷଣ ଓ ପୋଲିଂ ଇଣ୍ଟରଫେସ୍ (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) ପ୍ରଦାନ କରେ।

### TCP ପ୍ରବାହ ଓ କର୍ଣେଲ୍ ଇନକ୍ରିପ୍ସନ୍

- `tcp` ଫିଚର୍ ଓଦ୍ଧାପିତ ହେଲେ, `LinuxDriver` `TcpDriver` ଅମଲ କରେ, ଯାହାରେ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO ଜଣ୍ଡେସନ୍ ସମର୍ଥିତ), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ଏବଂ `tcp_shutdown` ଅନ୍ତର୍ଭୁକ୍ତ।
- `tcp` ଓ `ktls` ଏକସାଙ୍ଗେ ଓଦ୍ଧାପିତ ହେଲେ, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` ଟନ୍ତାନ୍ତ୍ର ଓ `TlsCryptoInfo` ଶୂର୍ଭ ଷ୍ଟ୍ରକ୍ଚର ଏକ୍ସପୋର୍ଟ ହୁଏ, `LinuxSock` କର୍ଣେଲ୍‌କୁ ସେଣ୍ଡ/ରିସିଭ୍ କି ଅିନ୍ject କରିବା ପାଇଁ ଉପଲବ୍ଧ `AsKtlsFd` ଅମଲ ପ୍ରଦାନ କରେ।

### UDP ବ୍ୟାଚ୍ ହାଣ୍ଡଲିଂ ଓ ସେଗମେଣ୍ଟ ଆଗ୍ରିଗେସନ୍

`udp` ଫିଚର୍ ଓଦ୍ଧାପିତ ହେବା ଆବଶ୍ୟକ।

- `LinuxDriver` `UdpDriver` ଅମଲ କରେ, ଯାହାରେ ସିଙ୍କ୍ କନଫିଗରେସନ୍ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ଆସିଙ୍କ୍ରୋନସ୍ ଶେକ୍ଷାଦିକ୍ ପ୍ୟାକେଟ୍ ଓ ବ୍ୟାଚ୍ ପ୍ରସ୍ତାବନ/ପ୍ରାପ୍ତନ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ଏବଂ ନନ-ବ୍ଲୋକିଂ ଫାଷ୍ଟ-ପାଥ୍ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ଅନ୍ତର୍ଭୁକ୍ତ।
- ଏକ ବ୍ୟାଚ୍‌ର ଉଚ୍ଚସ୍ଥା 64 ଟି ଡାଟାଗ୍ରାମ, GSO ଶେକ୍ଷାଦିକ୍ ପ୍ୟାକେଟ୍ ପେଲୋଡ୍ ଉଚ୍ଚସ୍ଥା ପ୍ରୋଟୋକଲ୍ ଫ୍ୟାମିଲି ଅନୁଯାୟୀ IPv4 65507 ବାଇଟ୍ / ନେଟିଭ୍ IPv6 65487 ବାଇଟ୍‌ରେ ସଂବେଗ୍ ହୁଏ (`gso_max_seg` ପ୍ରବେଦନ ବିଫଳ ବା ଡାଉଗ୍ଗ୍ରେଡ୍ ପରେ 1 ପ୍ରତ୍ୟାହାର କରେ); କର୍ଣେଲ୍ `UDP_SEGMENT` ସମର୍ଥନ ନକରିବା କିମ୍ବା ଅତ୍ୟୁଚ୍ଚସ୍ଥା ତ୍ରୁଟି ହେଲେ ଅଟୋମାଟିକ୍ ଭାବେ ବିଭାଜିତ କରେ କିମ୍ବା `sendmmsg` ପାଥ୍‌କୁ ଟିକେଇ ପ୍ରସ୍ତାବନ କରେ।

### Unix ଡୋମେନ୍ ସୋକେଟ୍

`uds` ଫିଚର୍ ଓଦ୍ଧାପିତ ହେବା ଆବଶ୍ୟକ।

- `LinuxDriver` `UdsDriver` ଅମଲ କରେ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ଏବଂ `uds_shutdown` ପ୍ରଦାନ କରେ, ପାଥ୍ ଓ ଅଭୂକ୍ତି ନେମ୍‌ସ୍ପେସ୍ ସୋକେଟ୍ ସମର୍ଥନ କରେ।

### ଫାଇଲ୍ ଅପରେସନ୍ ଓ ଶୂନ୍ୟ-କପ୍ଇ ପ୍ରସ୍ତାବନ

- `fs` ଫିଚର ସକ୍ରିୟ କଲେ `LinuxFile` ନିର୍ଯ୍ୟାତ୍ କରାଯାଏ (`raw_fd` ଓ `AsRawFd`), `LinuxDriver` `FsDriver` ଲମ୍ବନ କରେ, `direct_supported` ପର୍ୀକ୍ଷା, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ଓ `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ଦ୍ୱାରା ଯାଏ), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ଡିଫଲ୍ଟ `file_drop`, ସହିତ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ପ୍ରଦାନ କରେ।
- `fs` ଓ `tcp` ଏକସାଙ୍ଗେ ଓଦ୍ଧାପିତ ହେଲେ, `LinuxDriver` `SendFileDriver::send_file_raw` ଅମଲ କରେ, କୋର-ପେୟାଡ୍ ପାଇପ୍ କେଶ୍‌ରେ ରଖେ ଏବଂ `splice` ଦ୍ୱାରା ଫାଇଲ୍ ରେଞ୍ଜକୁ ଷ୍ଟ୍ରିମିଂ ସୋକେଟକୁ ଆସିଙ୍କ୍ରୋନସ୍ ଭାବେ ପ୍ରାବହିତ କରେ।

### ନନ-ଲିନୁକ୍ସ କ୍ରସ୍ ବ୍ଲଡ୍

ନନ-ଲିନୁକ୍ସ ଟାର୍ଗେଟ୍‌ରେ ଡ୍ରାଇଭର, ନେଟୱର୍କ ଓ ଫାଇଲ୍ ଟାଇପ୍ ଏକ୍ସପୋର୍ଟ ହୁଏ ନାହିଁ, କେବଳ `LinuxError` ଓ `From<LinuxError> for io::Error` ରଖାଯାଏ, ଯାହାଦ୍ୱାରା ଉପରୁଲେଭଲ୍ ୱୋର୍କସ୍ପେସ୍ macOS, Windows ଇତ୍ୟାଦି ପରିବେଶରେ କ୍ରସ୍-ପ୍ଲାଟଫର୍ମ କମ୍ପାଇଲେସନ୍ ଓ ଚେକ୍ ସମ୍ପୂର୍ଣ୍ଣ କରିପାରେ।
