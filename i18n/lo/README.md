# hio

ລະບົບ runtime ແບບ async ທີ່ໃຊ້ memory ນ້ອຍ ແຕ່ core ໜຶ່ງ ໃຊ້ thread ເລຂາດຽວ ທຸກ platform, ອອກແບບມາສຳລັບ storage engine ແລະ ການສົ່ງຮັບຂໍ້ມູນຜ່ານ network ເຫຼາຍ path.

ແຕ່ລະ execution core ເຄື່ອນໄຫວດ້ວຍຕົນເອງ ຜ່ານ event loop ແລະ memory pool ທີ່ເປັນຂອງຕົນເອງ, hot path ລົບ atomic operations ແລະ lock contention ອອກ, ແລະ ຫຼັງຈາກ peak ຂອງ concurrency ສູງຜ່ານໄປ ຈະຖອຍ physical memory ທີ່ຫວ່າງກັບ OS ດ້ວຍອັດຕະໂນມັດ.

## ຂໍ້ເດັ່ນ

- ແຈຣະຈາຍແຍກນິວເຄຼຍ: ຕົ້ນຫົວຈັງຫວະຕຳນອງຕົ້ນຕາ 56 ເບີດ, ເຮືອນພ້ອມຕັ້ງໄວ 2 KB ເຊື່ອມຕໍ່ກັບ ຮຸ້ງແຖບລະເມີດ overflow, ເຮືອນເວລາແຍກຂັ້ນລະຍະພອດ 4 KB, ມີມອຣີພື້ນຖານແຍກນິວເຄຼຍຕ່ຳກວ່າ 64 KB, ເສັ້ນທາງຮ້ອນມີແອັດຕາການກຳນົດສ່ວນສູນ.
- ການຖອຍ physical page ແບບ elastic: 4 KB micro-page two-layer bitmap slot table ນຳ monotonic generation lower bound ເພື່ອກັນ false hit, buffer pool ແບບ page-aligned 5 ໜ່ວຍ ຖອຍ physical memory ດ້ວຍອັດຕະໂນມັດຕາມ sliding water level, user-space memory ສຳລັບ idle connection 100,000 ຕາ ນ້ອຍກວ່າ 13 MB.
- ດີໄວເຈີ native ທົ່ວພລາດຟອມ: Linux ໃນເຄີນເນີວທັນສະໄໝ (5.1+) ໃຊ້ `io_uring` ໂດຍອັດຕະໂນມັດ ແລະ ຮັກສາ kernel offload, ເມື່ອເຄີນເນີວເກົ່າ ຫຼື ໃນ container ທີ່ຖືກຈຳກັດ ຈະກັບຄືນໄປໃຊ້ `epoll` ອັດຕະໂນມັດ, ສາມາດຊີ້ບອກໄດ້ຜ່ານ `RuntimeBuilder::backend` / `Backend` ຫຼື `HIO_LINUX_BACKEND`, ແລະ ກວດສອບ backend ທີ່ໃຊ້ຈິງຜ່ານ `Runtime::backend()`; macOS ສະໜັບສະໜູນ QoS ຂອງຕະໜອກໃຫຍ່/ນ້ອຍ ແລະ ເຕືອນ byte ຂອງ event; Windows ອັດສະນະ zero-byte liveness probe ແລະ threadless I/O ring. ແຕ່ລະພລາດຟອມ compile ແຍກຕ່າງຫາກເປັນບາກ.
- ການ tune ຕາມພລາດຟອມຢ່າງທຳເອົາ: ໃນຂະນະ build ຈະ probe ການໃຊ້ພະລັງງານຕ່ຳ, cgroup CPU quota ແລະ NUMA local node, ອັດຕະໂນມັດປ່ຽນໄປໃຊ້ interrupt wait, ເຫຼືອ kernel polling thread ແລະ ລັດແຈ້ງ ring queue ໃນ local node; blocking thread ຈະ degrade ຕາມພລາດຟອມ (macOS background QoS, Windows EcoQoS, Linux ຈຳກັດໃສ່ຊຸດ eff-core), ສາມາດ override ໄດ້ດ້ວຍ `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- ຄວາມສາມາດ orthogonal slices: network foundation, streaming transfer, datagram, local domain socket, file I/O, domain name resolution, encrypted transfer ແລະ hypertext request ແຍກກັນ, ເປີດ feature ຕາມຄວາມຕ້ອງການ, module ທີ່ບໍ່ເປີດ zero compilation cost.
- Ownership lease ທ້າງໃຈ: ທຸກ stack ແນໃສ່ ownership lease ແລະ managed window zero-copy model, encrypted stream ໃຊ້ in-place encryption/decryption ທີ່ບໍ່ໃຊ້ dual buffer ແລະ ສະໜັບສະໜຸນ kernel offloading, request engine ໃຊ້ inline site key ແລະ word-width vector scanning.

## ການວັດແທກປະສິດທິພາບ

ທຽບກັບ `tokio`, `smol`, `compio`, `monoio` ແລະ ນະຄະຕິຕາງໄຫວ, ເຮືອງ, ນະຄະຕິ byte ທຽບເທົ່າກັນ 11 ທຸງຈິງ, ຕັບເມີງ Linux (x86_64, aarch64), macOS ແລະ Windows, ລວມ 100 ສະຖານທີ່ທຽບໄດ້.

ອັດຕາເສີນເກົາມຊີຕຽບກັບຕາງຫຸ້ນທີ່ດີທີ່ສຸດ (ຫຼາຍກວ່າ 1 ໝາຍຄວາມວ່າ hio ໄວກວ່າ):

| ຫ້ອງ | ຈຳນວນທຸງ | ອັດຕາເສີນ |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

ອັດຕາການກຳນົດສ່ວນ, ການແກ້ໄຂຊື່ domain, ສັນຍານ, ອະລາໄໄໄ ແລະ ການສ້າງຈັງຫວະ ນຳໄປຂ້າງໜ້າຢ່າງຊັດເຈນ; ແຜ່ນ byte ນ້ອຍ echo ແລະ ຕາຕະລາງ slot ຍັງຊ້າກວ່າ, ການແຕກຕ່າງ ແລະ ດິນກໍາມະນະການປັບໃຫ້ດີຂຶ້ນ ຖືກບັນທຶກໃນ [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). ຕາຕະລາງວັດແທກ, ທຽບແຕ່ລະສະຖານທີ່ ແລະ ລາຍລະອຽດແຕ່ລະທຸງ ເບິ່ງ [ລາຍງານວັດແທກ](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## ໂຄງໂຄງ package ແບບ layer

ໂຄງການປະກອບດ້ວຍ 31 ຕົວສະມາຊິກໃນ workspace: ລະດັບ 6 ຕັ້ງ ແລະ POSIX base layer ລວມ 30 core crate, ນອກຈາກນີ້ຍັງມີ cross-runtime evaluation suite `hio_bench`.

1. Contract layer: `hio_trait` (buffer decomposition protocol, hardware topology, cross-core wake-up ແລະ orthogonal driver traits).
2. Base layer: `hio_slab` (intrusive linked list ແລະ micro-page slot table), `hio_buf` (raw pointer decomposition, non-atomic slice buffer, five-tier memory pool ແລະ general stream combinators), `hio_queue` (cross-process lock-free shared memory ring, sequence lock slot table ແລະ address wait synchronization).
3. POSIX base layer: `hio_posix` (POSIX wrapper ທີ່ Linux ແລະ macOS backend ຮ່ວມໃຊ້), `hio_linux_sys` (system primitives ທີ່ Linux event loop ສອງຕົວຮ່ວມໃຊ້), `hio_fsblock` (blocking file engine), `hio_reactor` (ready engine ທີ່ POSIX event loop ສອງຕົວຮ່ວມໃຊ້).
4. Backend layer: `hio_uring` (zero-wrapper ໃຊ້ `io_uring` ring ໂດຍກົງ), `hio_linux` (auto-adapt `io_uring` ແລະ `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, pure-memory deterministic chaos test backend `hio_mock` ແລະ bare-metal backend `hio_bare`.
5. Scheduling layer: `hio_exec` (single-core event loop ແລະ lazy-start blocking pool), `hio_sync` (stack-inline zero-heap-allocation synchronization primitives), `hio_mesh` (lazy-allocated cross-core channel mesh on demand), `hio_chan` (blocking ແລະ async lock-free channels).
6. Domain layer: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ແລະ `hio_req`.
7. Facade layer: `hio_macro` (pure stdlib zero-dependency procedural macro) ແລະ top-level static assembly facade `hio`.
8. Evaluation suite: `hio_bench` (cross-runtime benchmark evaluation).

## ການໃຊ້ ແລະ interface

ການແຍກຈັງຫວະ ແລະ ການພັດທະນາໂຄງສ້າງ ເບິ່ງ [issue](https://atomgit.com/net3/hio/tree/main/issue). ປ້ອມເຂົ້າປາມີຊື່ປ້ອມແມ່ນ `hio_runtime`, ຊື່ນະຄະຕິແມ່ນ `hio`.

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
