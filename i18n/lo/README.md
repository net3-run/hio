# hio

ລະບົບ runtime ແບບ async ທີ່ໃຊ້ memory ນ້ອຍ ແຕ່ core ໜຶ່ງ ໃຊ້ thread ເລຂາດຽວ ທຸກ platform, ອອກແບບມາສຳລັບ storage engine ແລະ ການສົ່ງຮັບຂໍ້ມູນຜ່ານ network ເຫຼາຍ path.

ແຕ່ລະ execution core ເຄື່ອນໄຫວດ້ວຍຕົນເອງ ຜ່ານ event loop ແລະ memory pool ທີ່ເປັນຂອງຕົນເອງ, hot path ລົບ atomic operations ແລະ lock contention ອອກ, ແລະ ຫຼັງຈາກ peak ຂອງ concurrency ສູງຜ່ານໄປ ຈະຖອຍ physical memory ທີ່ຫວ່າງກັບ OS ດ້ວຍອັດຕະໂນມັດ.

## ການວັດແທກປະສິດທິພາບ

11 ເຄື່ອງຈິງ ສ້າງໂປຣແກມແບບນິ້ມ, ປຽບທຽບເທິເຄື່ອງດຽວກັນກັບ `tokio`, `smol`, `compio`, `monoio` ແລະ ກະບົດສາເຂດຊ່ອງທາງ, ວາງຖັງ, ຄັງຂໍ້ມູນບາຍຕ່າງໆ, ຈັບກວດ Linux (x86_64, aarch64), macOS ແລະ Windows, ລວມ 103 ສະຖານທີ່ປຽບທຽບໄດ້. ອັດຕາເສີມຄວາມໄວມາດຕະຖືມູນເຊີໂມເຕຣກຂອງທຸກສະຖານທີ່ແມ່ນ ×1.4 (ໃຫຍ່ກວ່າ 1 ໝາຍເຫດວ່າ hio ໄວກວ່າ):

| ຫ້ອຍພື້ນທິ | ຈຳນວນເຄື່ອງ | ຄ່າມັດລຸນກະເພນີອັດຕາເລັດທັນທ້າຍ |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

ປະລິພຶດການປະສານງານພື້ນຖານ (×6.6), ການແກ້ໄຂຊື່ໂດເມນ (×4.4), ໂຕຈັບເວລາ (×3.8), ສັນຍານ (×3) ແລະ ການສ້າງທາສກ໌ (×2.6) ນຳໜ້າ, ຊ່ອງທາງ, ເຄືອຂ່າຍ ແລະ ຄລາຍແອນຕ໌ສຳລັບສົ່ງຄຳຮ້ອງຂໍ ໄດ້ຕາມທານມາດຕະຖານແລ້ວ (×1), ມີພຽງຕາຕະລາງສ໌ລອດ (×0.7) ທີ່ຍັງຄົງຕາຍຫຼັງ, ລາຍການປັບປຸງຖືກບັນທຶກໄວ້ໃນ [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). ການສະຫຼຸບຕາມປະເພດ, ການປຽບທຽບແຕ່ລະສະຖານະການ ແລະ ລາຍລະອຽດແຕ່ລະໜ່ວຍ ໃຫ້ເບິ່ງ [ລາຍງານປະເມີນ](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## ຂໍ້ເດັ່ນ

- ແຈຣະຈາຍແຍກນິວເຄຼຍ: ຕົ້ນຫົວຈັງຫວະຕຳນອງຕົ້ນຕາ 56 ເບີດ, ເຮືອນພ້ອມຕັ້ງໄວ 2 KB ເຊື່ອມຕໍ່ກັບ ຮຸ້ງແຖບລະເມີດ overflow, ເຮືອນເວລາແຍກຂັ້ນລະຍະພອດ 4 KB, ມີມອຣີພື້ນຖານແຍກນິວເຄຼຍຕ່ຳກວ່າ 64 KB, ເສັ້ນທາງຮ້ອນມີແອັດຕາການກຳນົດສ່ວນສູນ.
- ການກັບຄືນໜ້າໜ່ວຍຄວາມຈຳທາງກາຍະພາບແບບຍືດຫຍຸ່ນ: ຕາຕະລາງສ໌ລອດແບບບິດໄມທູສອງຊັ້ນສຳລັບໜ້າໜ່ວຍຄວາມຈຳຂະໜາດ 4 KB ຮ່ວມກັບ `PagedGenSlab` ທີ່ບໍ່ມີເງື່ອນໄຂກວດກາ ພ້ອມໂຕເກັບຂອບເຂດລຸ່ມສຸດຂອງລຸ້ນແບບເພີ່ມຂຶ້ນເພື່ອປ້ອງກັນການກວດພົບຜິດ, ກອງທຶນບັບເຟີສຳລັບການຈັດຂະໜາດໜ້າໜ່ວຍຄວາມຈຳຫ້າລະດັບຈະຄືນຄວາມຈຳທາງກາຍະພາບໂດຍອັດຕະໂນມັດຕາມລະດັບນ້ຳແບບເລື່ອນ; ເມື່ອໃຊ້ຮ່ວມກັບໂມດູນ `idle` ຂອງ `hio_tcp`, ເຊື່ອມຕໍ່ TCP ທີ່ບໍ່ໄດ້ໃຊ້ງານ 20,000 ເຊື່ອມຕໍ່ໃນ Linux ໃຊ້ພື້ນທີ່ຮີບພຽງ 15 ໄບຕ໌ຕໍ່ເຊື່ອມຕໍ່ (ພື້ນທີ່ຮີບທັງໝົດ 311.2 KiB, ເບິ່ງລາຍລະອຽດໃນ [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) ແລະ [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- ດີໄວເຈີ native ທົ່ວພລາດຟອມ: Linux ໃນເຄີນເນີວທັນສະໄໝ (5.1+) ໃຊ້ `io_uring` ໂດຍອັດຕະໂນມັດ ແລະ ຮັກສາ kernel offload, ເມື່ອເຄີນເນີວເກົ່າ ຫຼື ໃນ container ທີ່ຖືກຈຳກັດ ຈະກັບຄືນໄປໃຊ້ `epoll` ອັດຕະໂນມັດ, ສາມາດຊີ້ບອກໄດ້ຜ່ານ `RuntimeBuilder::backend` / `Backend` ຫຼື `HIO_LINUX_BACKEND`, ແລະ ກວດສອບ backend ທີ່ໃຊ້ຈິງຜ່ານ `Runtime::backend()`; macOS ສະໜັບສະໜູນ QoS ຂອງຕະໜອກໃຫຍ່/ນ້ອຍ ແລະ ເຕືອນ byte ຂອງ event; Windows ອັດສະນະ zero-byte liveness probe ແລະ threadless I/O ring. ແຕ່ລະພລາດຟອມ compile ແຍກຕ່າງຫາກເປັນບາກ.
- ການ tune ຕາມພລາດຟອມຢ່າງທຳເອົາ: ໃນຂະນະ build ຈະ probe ການໃຊ້ພະລັງງານຕ່ຳ, cgroup CPU quota ແລະ NUMA local node, ອັດຕະໂນມັດປ່ຽນໄປໃຊ້ interrupt wait, ເຫຼືອ kernel polling thread ແລະ ລັດແຈ້ງ ring queue ໃນ local node; blocking thread ຈະ degrade ຕາມພລາດຟອມ (macOS background QoS, Windows EcoQoS, Linux ຈຳກັດໃສ່ຊຸດ eff-core), ສາມາດ override ໄດ້ດ້ວຍ `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- ຄວາມສາມາດ orthogonal slices: network foundation, streaming transfer, datagram, local domain socket, file I/O, domain name resolution, encrypted transfer ແລະ hypertext request ແຍກກັນ, ເປີດ feature ຕາມຄວາມຕ້ອງການ, module ທີ່ບໍ່ເປີດ zero compilation cost.
- Ownership lease ທ້າງໃຈ: ທຸກ stack ແນໃສ່ ownership lease ແລະ managed window zero-copy model, encrypted stream ໃຊ້ in-place encryption/decryption ທີ່ບໍ່ໃຊ້ dual buffer ແລະ ສະໜັບສະໜຸນ kernel offloading, request engine ໃຊ້ inline site key ແລະ word-width vector scanning.

## ໂຄງໂຄງ package ແບບ layer

ພື້ນທີ່ເຮັດວຽກຖືກແບ່ງເປັນຊັ້ນຕາມທິດທາງຂໍ້ຂຶ້ນຕາມ: ສັນຍາ, ພື້ນຖານ, ພື້ນຖານ POSIX, ພາຍຫຼັງ, ການຈັດສັນ, ຂອບເຂດ ແລະ ໂປຣໂຕຄອນ, ແອັບພລິເຄຊັນ, ໜ້າສຳຜັດ, ນອກຈາກນີ້ຍັງມີຊຸດການປະເມີນທີ່ໃຊ້ຮ່ວມກັນລະຫວ່າງຮັນໄທມ. ແຕ່ລະຊັ້ນອາໄສພຽງຊັ້ນທີ່ຢູ່ລຸ່ມເທົ່ານັ້ນ, ສະມາຊິກສາມາດປ່ອຍອອກໄດ້ແບບເອກະລາດ.

1. Contract layer: `hio_trait` (buffer decomposition protocol, hardware topology, cross-core wake-up ແລະ orthogonal driver traits).
2. Base layer: `hio_slab` (intrusive linked list ແລະ micro-page slot table), `hio_buf` (raw pointer decomposition, non-atomic slice buffer, five-tier memory pool ແລະ general stream combinators), `hio_queue` (cross-process lock-free shared memory ring, sequence lock slot table ແລະ address wait synchronization).
3. ຫ້ອຍພື້ນ POSIX: `hio_posix` (ຫ້ອຍພື້ນ POSIX ທີ່ຫ້ອຍພື້ນ Linux ແລະ macOS ສືບຕໍ່ໃຊ້ພ້ອມກັນ), `hio_linux_sys` (ມື່ອຍໂຕພື້ນທິເຄື່ອງສາຍເຄື່ອງມືທີ່ຫ້ອຍພື້ນ Linux ທັງ 2 ຈຸດກາງເຫືອຂຶ້ນໃຊ້ພ້ອມກັນ), `hio_fsblock` (ມື່ອຍໂຕເທັກໂນໂລຈີຈາມບໍ່ບັອດ, ສ້າງການແທນຈາມໂຕ ຜ່ານ `fs_driver_impl!`), `hio_reactor` (ມື່ອຍໂຕພື້ນພ້ອມກັນຂອງຫ້ອຍພື້ນ POSIX ທັງ 2, ສ້າງການແທນໂຕເມັດສອກ ຜ່ານ `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ແລະ `uds_driver_impl!`).
4. ຫ້ອຍພື້ນຕັ້ງແຖບ: `hio_uring` (ເຊື່ອມຕໍ່ກັບໜຽວ `io_uring` ຍ້ອນຕໍ່ໄປບໍ່ມີຫ້ອຍພື້ນພ້ອມ, ຫ້ອຍພື້ນຫຼາຍ shot ໃຊ້ມື່ອຍໂຕປັບຕັ້ງ `multishot` ພ້ອມກັນ), `hio_linux` (ປັບ `io_uring` ແລະ `epoll` ດ້ວຍຕົນເອງ), `hio_epoll`, `hio_mac`, `hio_win`, ຫ້ອຍພື້ນປັບພັດທະນາແບບຄ້ອມເທືອນ `hio_mock` ແລະ ຫ້ອຍພື້ນເທົ່າໜ້າ `hio_bare`. ໂຕເມັດສອກ ແລະ ຈາມໂຕຂອງ `hio_epoll` ແລະ `hio_mac` ສ້າງໂດຍມື່ອຍໂຕເມືອງຂອງຫ້ອຍພື້ນ, ສືບສະຖິດພຽງແຕ່ຫ້ອຍພື້ນຂອງເຕົາຕອນ, ຫ້ອຍພື້ນຕັ້ງແຖບ ແລະ ສືນສືນສ່ວນສື່ຂອງເຄື່ອງ.
5. Scheduling layer: `hio_exec` (single-core event loop ແລະ lazy-start blocking pool), `hio_sync` (stack-inline zero-heap-allocation synchronization primitives), `hio_mesh` (lazy-allocated cross-core channel mesh on demand), `hio_chan` (blocking ແລະ async lock-free channels).
6. ຂອບເຂດ ແລະ ຊັ້ນໂປຣໂຕຄອນ: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ແລະ `hio_req`, ພ້ອມທັງ `hio_http_base` ທີ່ລູກຄ້າ ແລະ ເຊີບເວີ ໃຊ້ຮ່ວມກັນ (ໄວຍະກຳຟີລຖ, Huffman ແລະ ເລກໂທລະພາບແບບມີຕົ້ນກຳ ທີ່ HTTP/1.1, HTTP/2 ແລະ HTTP/3 ໃຊ້ຮ່ວມ), `hio_h2` (HPACK, ການເຂົ້າລະຫັດ/ຖອດລະຫັດເຟຣມ RFC 9113 ແລະ ເກດການລາມຂໍ້ມູນແບບ single-core) ແລະ `hio_http1` (ການສະແກນບາຍດຄວບຄຸມ SIMD, ແຖວ token ຂອງ RFC 9110, ການແຍກແຖວຟີລຖ, ໜ້າຕ່າງອ່ານລ່ວງໜ້າ ແລະ ການຖອດລະຫັດ chunked).
7. ຊັ້ນແອັບພລິເຄຊັນ: `hio_srv` (ເຊີບເວີ HTTP/1.1, HTTP/2 ແລະ HTTP/3), `hio_srv_mw` (ມິດເວີ HTTP ເອົາໄວ້ໃຊ້ທົ່ວໄປ: IP ຄລາຍແອນຕ໌ທີ່ໄວ້ໃຈໄດ້, CORS, ຂໍ້ຈຳກັດຂະໜາດພາກສ່ວນຂອງຄຳຮ້ອງຂໍ ແລະ ເວລາໃນການຮັບມືຄຳຮ້ອງຂໍ), `hio_restart` (ການຮັບ-ສົ່ງການຟັງສັນໂດຍບໍ່ມີການຂັດຈັງຫວະ ແລະ ການແຈກຢາຍດ້ວຍ eBPF), `hio_quic` (ການສົ່ງຂໍ້ຄວາມ QUIC), `hio_quic_dcid` (ໂຄງສ້າງ ID ເຊື່ອມຕໍ່ຈຸດໝາຍ QUIC ທີ່ໃຫ້ສະເຕັກຜູ້ໃຊ້ ແລະ eBPF ສຳລັບການເລື່ອງທາງເມື່ອເລີ່ມໃໝ່ໃຊ້ຮ່ວມກັນ), `hio_h3` (HTTP/3 ແລະ QPACK), `hio_api_core` (ໂຕເຄີ RPC ເທິງຄອບເຄື່ອງດຽວ), `hio_api_cookie` (ມິດເວີ ແລະ ໂຕສະກັດ Cookie ຂອງອຸປະກອນ), `hio_api_captcha` (ໂຕສະກັດຂໍ້ຢືນຢັນການລອງໃຊ້ CAPTCHA ໃໝ່), `hio_api_gen` (ການສະແກນ API ແບບບໍ່ໃຊ້ໂມໂຄ ແລະ ການສ້າງລະຫັດ), `hio_cert` (ການເຊົ່າຄ້າເຊີຕິຟິເຄດແບບໄດນາມິກເທິງຄອບເຄື່ອງດຽວ) ແລະ `hio_cert_trait` (ສັນຍາສຳລັບການໂຫຼດເຊີຕິຟິເຄດ).
8. ຊັ້ນໜ້າສຳຜັດ: `hio_macro` (ໂມໂຄແບບໂປຣເຊດສັນທີ່ບໍ່ມີຂໍ້ຂຶ້ນຕາມ ແລະ ໃຊ້ພຽງຫໍ່ເລີ່ມຕົ້ນມາດຕະຖານ) ແລະ ໜ້າສຳຜັດການຕໍ່ເຊື່ອມແບບສະຖິດຊັ້ນເທິງ `hio` (ທັງຊື່ພາກສ່ວນ ແລະ ຊື່ຫໍ່ເລີ່ມຕົ້ນແມ່ນ `hio`, ການປັບແຕ່ງພາຍໃນ ແລະ ເຄື່ອງໝາຍການເຊື່ອມຕໍ່ຖືກປິດໄວ້ດ້ວຍ `#[doc(hidden)]`).
9. ຊຸດຕະກຳ: `hio_bench` (ລັດັ່ງປະສິດທິພາບລັບ runtime ກ່າວ) ແລະ `hio_bench_mem` (ການພິສູດເຄື່ອນໄຫວສະຖານທີ່ເນື້ອຕໍ່ຫຼາຍເວລາໃນເປີດແຍກ).

## ການໃຊ້ ແລະ interface

ການແບ່ງງານ ແລະ ການພັດທະນາສະບາຍກຽນ ເບິ່ງ [issue](https://atomgit.com/net3/hio/tree/main/issue). ຊື່ໂປແກກຂອງໂປແກກເຝາເຊັດ ແມ່ນ `hio`, ຊື່ລັບຣາຣີ ແມ່ນ `hio`.

ໜ້າສຳຜັດເປີດໃຊ້ `macro`, `epoll`, `uring` ເປັນຄ່າເລີ່ມຕົ້ນ; ຕົວຢ່າງແບບຄອບເຄື່ອງດຽວຂ້າງລຸ່ມຕ້ອງເປີດຄຸນສົມບັດ `req` (ເຊິ່ງຈະນຳເອົາ `tcp`, `dns`, `tls`, `fs` ເຂົ້າມາໂດຍນັ້ນ), ຕົວຢ່າງແບບຫຼາຍຄອບເຄື່ອງຕ້ອງເປີດ `tcp`.

ໜ້າປະຕູຍັງເປີດໃຫ້ໃຊ້ `hio::slab` ແຖວຊ່ອງທົ່ວໄປ, `hio::http` ໄວຍະກຳຮູບແບບແຖວ ແລະ ການເຂົ້າລະຫັດ/ຖອດລະຫັດ, ພ້ອມທັງ `hio::mock` ເຊີບເວີທົດສອບແບບກຳນົດຜົນໄດ້; ການປະຕິບັດງານ ແລະ ການທົດສອບໂປຣໂຕຄອນສາມາດນຳມາໃຊ້ຊ້ຳໄດ້ໂດຍກົງ ໂດຍບໍ່ຈຳເປັນຕ້ອງເຊື່ອມຕໍ່ກັບແປກເຈັດຊັ້ນລຸ່ມໂດຍກົງ.

ຕົວຢ່າງ run ແບບ minimal ເລຂາດຽວ core:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // ສ້າງຄລາຍເນີ້ນ ແລະ ສົ່ງຄຳຮ້ອງ HTTPS, ຕາຍຕັ້ງກະທານສະເປສຸດທິ
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### ໜ້າສຳຜັດທີ່ສະດວກໃຊ້

ແປ້ງໜ້າ `hio::tcp` ເພີ່ມຟັງຊັນສະດວກເພັດ ໃສ່ແກ່ກ runtime ແປ່ ບໍ່ຕ້ອງສ້າງ `NetCore` ໂດຍມື:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: ເຊື່ອມລູກທີມຢູ່ແກ່ກ runtime ແປ່, ທີ່ສຸດເປີດການນຳໃຊ້ຮ້ອນລູກທີມ.
- `connect`: ເຊື່ອມຕໍ່ລູກທີມຈຳນວນ.
- `connect_host` (ຕ້ອງໃຊ້ຄຸນສົມບັດ `dns`): ເຊື່ອມຕໍ່ໂດຍກົງດ້ວຍ IP ໃນຮູບແບບຕົວເລກ; ສຳລັບຊື່ໂດເມນຈະແກ້ໄຂແບບສະຫຼັບກັນລະຫວ່າງ A/AAAA ແລະ ລຸ້ນແຂ່ງກັບທຸກທີ່ຢູ່ໂດຍຈັດເວລາໃຫ້ຫ່າງກັນ, ທີ່ຢູ່ທີ່ບໍ່ດີ ຫຼື ທີ່ຢູ່ທີ່ຕາຍໄປແລ້ວສູນເສຍພຽງສ່ວນນ້ອຍຂອງ RTT ໜຶ່ງເທົ່ານັ້ນ.
- `hio::current_resolver` / `hio::try_current_resolver`: ຮັບເອົາໂຕແກ້ໄຂທີ່ຢູ່ໃນເທຣດຂອງຄອບເຄື່ອງປັດຈຸບັນ.

ໜ້າສຳຜັດທີ່ສະດວກໃຊ້ທາງດ້ານບັບເຟີ ແລະ ເຟລ໌:

- `hio::buf::ReadRentExt::append(buf)`: ຄອບໂດຍກົງເຂົ້າໃນບົວທຽນຂອງ `Vec` ແລະ ປັບພາກຕັ້ງ, ບົວທຽນເປັນສູນຄືນ `Ok(0)`, ບໍ່ເກີດການຈັດຖາວະກາງ.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: ຍັງຢູ່ຈຸດປັບໃຫ້ເປັນຜູ້ຮັບປະກອບ, ແປ້ງຫຼັງນຳສົ່ງຕາມຄ່າປັບໂດຍກົງ, ຍັງໃນເຂດບໍ່ເຊື່ອມໂທດຫຼາຍຕາມກັນໄດ້ຢູ່ໃນກາງໂດຍໄວ.

ຕົວຢ່າງ listen ແບບ symmetric ເຫຼາຍ core (zero cross-core queue overhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // ປັບແລະຟື່ນໃຊ້ທີ່ຢູ່ຝັນ
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // ຮັບຂໍ້ຄວາມຜ່ານໜ້າຕ່າງທີ່ຈັດການໃຫ້, ແລ້ວຂຽນກັບຄືນໃນຮູບແບບເດີມ (`write` ຈະປັບຕົວເພື່ອບໍ່ກັບຄັອບີ້ຕາມຂະໜາດຂອງພາກສ່ວນຂໍ້ມູນ)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
