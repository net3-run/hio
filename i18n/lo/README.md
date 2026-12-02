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

ພື້ນຖື່ນການສຳປະສິດ（×6.6）, ການແກ້ໄຂຊື່ໂດເຊນ（×4.4）, ໄມ້ໂມງ（×3.8）, ສັນຍານ（×3）ແລະ ການດຶງໜ້າທີ່（×2.6）ນຳໜ້າ, ແຖບ, ໂຖ ແລະ ຄລາຍເນັບຄຳຮ້ອງ ເຊັ່ງກັນກັບມາດຕະຖານ（×1）ແລ້ວ, ມີແຕ່ຕາຕະລາງຊ່ອງ（×0.7）ຍັງຕົກຫຼັງ, ລາຍການປັບປຸງບັນທຶກໄວ້ໃນ [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)。ການລວມຜົນແບ່ງປະເພດ, ການປຽບທຽບເທື່ອລະສະຖານະການ ແລະ ລາຍລະອຽດແຕ່ລະເຄື່ອງ ເບິ່ງ [ລາຍງານການວັດແທກປະສິດທິພາບ](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)。

## ຂໍ້ເດັ່ນ

- ແຈຣະຈາຍແຍກນິວເຄຼຍ: ຕົ້ນຫົວຈັງຫວະຕຳນອງຕົ້ນຕາ 56 ເບີດ, ເຮືອນພ້ອມຕັ້ງໄວ 2 KB ເຊື່ອມຕໍ່ກັບ ຮຸ້ງແຖບລະເມີດ overflow, ເຮືອນເວລາແຍກຂັ້ນລະຍະພອດ 4 KB, ມີມອຣີພື້ນຖານແຍກນິວເຄຼຍຕ່ຳກວ່າ 64 KB, ເສັ້ນທາງຮ້ອນມີແອັດຕາການກຳນົດສ່ວນສູນ.
- ການຖອຍ physical page ແບບ elastic: 4 KB micro-page two-layer bitmap slot table ນຳ monotonic generation lower bound ເພື່ອກັນ false hit, buffer pool ແບບ page-aligned 5 ໜ່ວຍ ຖອຍ physical memory ດ້ວຍອັດຕະໂນມັດຕາມ sliding water level, user-space memory ສຳລັບ idle connection 100,000 ຕາ ນ້ອຍກວ່າ 13 MB.
- ດີໄວເຈີ native ທົ່ວພລາດຟອມ: Linux ໃນເຄີນເນີວທັນສະໄໝ (5.1+) ໃຊ້ `io_uring` ໂດຍອັດຕະໂນມັດ ແລະ ຮັກສາ kernel offload, ເມື່ອເຄີນເນີວເກົ່າ ຫຼື ໃນ container ທີ່ຖືກຈຳກັດ ຈະກັບຄືນໄປໃຊ້ `epoll` ອັດຕະໂນມັດ, ສາມາດຊີ້ບອກໄດ້ຜ່ານ `RuntimeBuilder::backend` / `Backend` ຫຼື `HIO_LINUX_BACKEND`, ແລະ ກວດສອບ backend ທີ່ໃຊ້ຈິງຜ່ານ `Runtime::backend()`; macOS ສະໜັບສະໜູນ QoS ຂອງຕະໜອກໃຫຍ່/ນ້ອຍ ແລະ ເຕືອນ byte ຂອງ event; Windows ອັດສະນະ zero-byte liveness probe ແລະ threadless I/O ring. ແຕ່ລະພລາດຟອມ compile ແຍກຕ່າງຫາກເປັນບາກ.
- ການ tune ຕາມພລາດຟອມຢ່າງທຳເອົາ: ໃນຂະນະ build ຈະ probe ການໃຊ້ພະລັງງານຕ່ຳ, cgroup CPU quota ແລະ NUMA local node, ອັດຕະໂນມັດປ່ຽນໄປໃຊ້ interrupt wait, ເຫຼືອ kernel polling thread ແລະ ລັດແຈ້ງ ring queue ໃນ local node; blocking thread ຈະ degrade ຕາມພລາດຟອມ (macOS background QoS, Windows EcoQoS, Linux ຈຳກັດໃສ່ຊຸດ eff-core), ສາມາດ override ໄດ້ດ້ວຍ `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- ຄວາມສາມາດ orthogonal slices: network foundation, streaming transfer, datagram, local domain socket, file I/O, domain name resolution, encrypted transfer ແລະ hypertext request ແຍກກັນ, ເປີດ feature ຕາມຄວາມຕ້ອງການ, module ທີ່ບໍ່ເປີດ zero compilation cost.
- Ownership lease ທ້າງໃຈ: ທຸກ stack ແນໃສ່ ownership lease ແລະ managed window zero-copy model, encrypted stream ໃຊ້ in-place encryption/decryption ທີ່ບໍ່ໃຊ້ dual buffer ແລະ ສະໜັບສະໜຸນ kernel offloading, request engine ໃຊ້ inline site key ແລະ word-width vector scanning.

## ໂຄງໂຄງ package ແບບ layer

ໂຄງການມີສະມາຊິກພື້ນທີ່ເຮັດວຽກ 32 ແປ້ງ: ແປ້ງຄ້ອງແກ່ກ 30 ແປ້ງ ແບ່ງເປັນ 7 ກຸ່ມຄື ແປ້ສັນຍາ, ແປ້ພື້ນຖານ, POSIX ພື້ນຖານ, ແປ້ຫຼັງ, ແປ້ຈັດຕາ, ແປ້ເຂດ ແລະ ແປ້ໜ້າ, ຍັງມີຊຸດທົດສອບຂ້າມ runtime `hio_bench` ແລະ ແປ້ປັບແຕ່ງ Ctrl+C `hio_ctrl_c` ອີງ.

1. Contract layer: `hio_trait` (buffer decomposition protocol, hardware topology, cross-core wake-up ແລະ orthogonal driver traits).
2. Base layer: `hio_slab` (intrusive linked list ແລະ micro-page slot table), `hio_buf` (raw pointer decomposition, non-atomic slice buffer, five-tier memory pool ແລະ general stream combinators), `hio_queue` (cross-process lock-free shared memory ring, sequence lock slot table ແລະ address wait synchronization).
3. ຫ້ອຍພື້ນ POSIX: `hio_posix` (ຫ້ອຍພື້ນ POSIX ທີ່ຫ້ອຍພື້ນ Linux ແລະ macOS ສືບຕໍ່ໃຊ້ພ້ອມກັນ), `hio_linux_sys` (ມື່ອຍໂຕພື້ນທິເຄື່ອງສາຍເຄື່ອງມືທີ່ຫ້ອຍພື້ນ Linux ທັງ 2 ຈຸດກາງເຫືອຂຶ້ນໃຊ້ພ້ອມກັນ), `hio_fsblock` (ມື່ອຍໂຕເທັກໂນໂລຈີຈາມບໍ່ບັອດ, ສ້າງການແທນຈາມໂຕ ຜ່ານ `fs_driver_impl!`), `hio_reactor` (ມື່ອຍໂຕພື້ນພ້ອມກັນຂອງຫ້ອຍພື້ນ POSIX ທັງ 2, ສ້າງການແທນໂຕເມັດສອກ ຜ່ານ `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ແລະ `uds_driver_impl!`).
4. ຫ້ອຍພື້ນຕັ້ງແຖບ: `hio_uring` (ເຊື່ອມຕໍ່ກັບໜຽວ `io_uring` ຍ້ອນຕໍ່ໄປບໍ່ມີຫ້ອຍພື້ນພ້ອມ, ຫ້ອຍພື້ນຫຼາຍ shot ໃຊ້ມື່ອຍໂຕປັບຕັ້ງ `multishot` ພ້ອມກັນ), `hio_linux` (ປັບ `io_uring` ແລະ `epoll` ດ້ວຍຕົນເອງ), `hio_epoll`, `hio_mac`, `hio_win`, ຫ້ອຍພື້ນປັບພັດທະນາແບບຄ້ອມເທືອນ `hio_mock` ແລະ ຫ້ອຍພື້ນເທົ່າໜ້າ `hio_bare`. ໂຕເມັດສອກ ແລະ ຈາມໂຕຂອງ `hio_epoll` ແລະ `hio_mac` ສ້າງໂດຍມື່ອຍໂຕເມືອງຂອງຫ້ອຍພື້ນ, ສືບສະຖິດພຽງແຕ່ຫ້ອຍພື້ນຂອງເຕົາຕອນ, ຫ້ອຍພື້ນຕັ້ງແຖບ ແລະ ສືນສືນສ່ວນສື່ຂອງເຄື່ອງ.
5. Scheduling layer: `hio_exec` (single-core event loop ແລະ lazy-start blocking pool), `hio_sync` (stack-inline zero-heap-allocation synchronization primitives), `hio_mesh` (lazy-allocated cross-core channel mesh on demand), `hio_chan` (blocking ແລະ async lock-free channels).
6. Domain layer: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ແລະ `hio_req`.
7. ໜ້າຕາ: `hio_macro` (ມື່ອຍໂຕ macro ທີ່ບໍ່ໃຊ້ອົງຄະນະອື່ນນອກຈາກ std library) ແລະ ໜ້າຕາປັບພັດທະນາແບບ static ເທັກນິກ `hio` (ຊື່ package ແລະ ຊື່ library ກໍ່ເປັນ `hio`, ສ່ວນປັບພັດທະນາ ແລະ ເຄື່ອງໝາຍເສັ້ນທາງພາຍໃນປິດດ້ວຍ `#[doc(hidden)]`).
8. ຊັ້ນການປັບຕົວ: `hio_ctrl_c` (ຕົວລັອກການສຳຫຼວດ `Ctrl+C` ຢູ່ເທິງດ້ານໜ້າ, ອີງໃສ່ຄຸນສົມບັດ `signal` ຂອງ `hio`).
9. Evaluation suite: `hio_bench` (cross-runtime benchmark evaluation).

## ການໃຊ້ ແລະ interface

ການແບ່ງງານ ແລະ ການພັດທະນາສະບາຍກຽນ ເບິ່ງ [issue](https://atomgit.com/net3/hio/tree/main/issue). ຊື່ໂປແກກຂອງໂປແກກເຝາເຊັດ ແມ່ນ `hio`, ຊື່ລັບຣາຣີ ແມ່ນ `hio`.

ເນີຍພື້ນ ຕັ້ງຄ່າເລີ່ຍເປີດໃຊ້ພຽງ `macro` ເທົ່ານັ້ນ; ຕົວຢ່າງແຄີບດຽວຂ້າງລຸ່ມຕ້ອງເປີດ `req` (ນຳເອົາ `tcp`, `dns`, `tls`, `fs` ດ້ວຍຕົນເອງ), ຕົວຢ່າງຫຼາຍແຄີບຕ້ອງເປີດ `tcp`.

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

### ເພີ່ມຕົວເຊື່ອມຕໍ່ໃໝ່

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
- `connect_host`: ເຊື່ອມຕໍ່ຈຳເລກ IP ໂດຍກົງ; ເອກະຣະສຳປະສິດແກ້ໂຈດປະສົມ A/AAAA ແລະ ຕ່ອງຊ່ວງເວລາທັນແຕ່ລະລູກທີມ, ຄອບຄົວແປກ ຫຼື ລູກທີມເກີດສູນໄປແປກ RTT ເທົ່ານັ້ນ.
- `hio::dns::current_resolver` / `try_current_resolver`: ໄດ້ເອກະຣະສຳປະສິດໃນເທັດຂອງແກ່ກ runtime ແປ່.

ຕາແມ່ນບັຟເບີ ແລະ ໄຟລ໌ເພີ່ມອິນເຕີເຟສສ໌ 2 ແປ້ງ:

- `hio::buf::ReadRentExt::append(buf)`: ຄອບໂດຍກົງເຂົ້າໃນບົວທຽນຂອງ `Vec` ແລະ ປັບພາກຕັ້ງ, ບົວທຽນເປັນສູນຄືນ `Ok(0)`, ບໍ່ເກີດການຈັດຖາວະກາງ.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: ຍັງຢູ່ຈຸດປັບໃຫ້ເປັນຜູ້ຮັບປະກອບ, ແປ້ງຫຼັງນຳສົ່ງຕາມຄ່າປັບໂດຍກົງ, ຍັງໃນເຂດບໍ່ເຊື່ອມໂທດຫຼາຍຕາມກັນໄດ້ຢູ່ໃນກາງໂດຍໄວ.

ການເດີນຕາ `Ctrl+C` / `SIGTERM` ເບິ່ງແປ້ງແຍກ [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

ຕົວຢ່າງ listen ແບບ symmetric ເຫຼາຍ core (zero cross-core queue overhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // ປັບແລະຟື່ນໃຊ້ທີ່ຢູ່ຝັນ
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // ອັດຕະໂນມັດການຮັບຜ່ານຕ່າງບັນທຶກ, ຫຼັງຈາກນັ້ນຊື້ນຂໍ້ມູນກັບຄືນແບບບໍ່ມີການຊື້ນ
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
