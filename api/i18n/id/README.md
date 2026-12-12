# hio_api

Kerangka kerja terpadu untuk HTTP (HTTP/1.1, HTTP/2, HTTP/3), cache sertifikat dinamis, dan pemrosesan batch streaming, dibangun di atas runtime asinkron thread-lokal hio dan penkodean biner kolumnar [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Permintaan RPC secara seragam menggunakan PUT; input, output, dan kesalahan bisnis semuanya dikodekan dengan icode. Satu permintaan mendukung pemanggilan konkuren multiplex dan pengiriman streaming dari sisi server, serta secara otomatis menghasilkan enumerasi inkremental dan modul pemanggilan sisi browser melalui pemindaian nol-makro berbasis konvensi murni.

## Tujuan Desain

- Server multiprotokol terpadu: Secara default menyediakan HTTP/1.1, dengan TLS, HTTP/2, serta QUIC dan HTTP/3 yang dikembangkan sepenuhnya secara internal dapat diaktifkan sesuai kebutuhan melalui feature. Mengekspos abstraksi rute dan respons streaming yang konsisten ke luar.
- Arsitektur nol-kunci thread-lokal: Melanjutkan model event loop eksklusif per-inti dari hio. Jalur panas tidak memperkenalkan kunci antar-inti, operasi atomik, atau boxing distribusi dinamis. Rantai middleware distatiskan pada saat kompilasi.
- Pemrosesan batch berkelompok dan streaming multiplex: Mendukung pemasangan middleware independen pada rute. Pemanggilan konkuren pada rute yang sama dikemas menjadi satu pengiriman PUT. Sisi server mengeksekusi secara konkuren dan menulis kembali melalui streaming dengan pembingkaian eksplisit sesuai urutan penyelesaian, sekaligus mendukung pengiriman berkelanjutan dari sisi server untuk satu pemanggilan.
- Mekanisme penghalang header tulis: Generator kode memindai tanda tangan antarmuka pada saat kompilasi untuk memeriksa apakah mengandung SetCookie atau SetHeader, lalu menghasilkan RpcHandler::writes_head. Sisi server menunda pengiriman header respons hingga semua panggilan penulisan header selesai, kemudian mengirimkan header secara gabungan dan melanjutkan output streaming setelah semuanya siap.
- Cache sertifikat dinamis tanpa kunci per-inti: Memuat dan menggabungkan permintaan konkuren sesuai kebutuhan berdasarkan SNI, mendukung berbagi wildcard dan callback kedaluwarsa. Instans cache yang sama menghasilkan konfigurasi server TCP dan QUIC secara terpisah berdasarkan ALPN.
- Generator kode nol-makro berbasis konvensi murni: Menggunakan analisis sintaks Rust untuk memindai direktori konvensi dan fungsi asinkron publik, secara inkremental memelihara enumerasi fungsi dan dispatcher dengan nomor yang tidak pernah digunakan kembali. Menghasilkan modul JS dengan tree-shaking sesuai kebutuhan dan deklarasi tipe lengkap berdasarkan [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Penggabungan batch otomatis transparan dan pengulangan kode verifikasi: Runtime browser menjalankan mikro-tugas untuk penggabungan batch otomatis berdasarkan rute. Pemanggilan streaming sisi server dikirim secara independen dan mendukung pembatalan. Saat kode status verifikasi terpicu, popup tidak digabungkan; setiap pemanggilan diulang secara terpisah dan kredensial dikirim kembali melalui header permintaan.
- Restart tanpa interupsi dan penghentian yang elegan: Mengintegrasikan ShutdownFlag untuk mengosongkan antrean saat penghentian. Untuk Linux, menyediakan proses restart panas tanpa kehilangan paket yang bekerja dengan systemd, mencakup migrasi TCP dan perutean kernel QUIC berbasis pengkodean DCID.

## Pembagian Modul

Direktori api hanya berisi paket RPC tingkat atas:

- api/core (hio_api_core): Kernel pemrosesan batch streaming berbasis icode. Mendefinisikan pembingkaian respons eksplisit, kode status State, konteks permintaan Ctx dan pembacaan atribut, cache ekstraktor dalam batch yang sama, penghalang header tulis RpcHandler::writes_head, serta StreamTx.
- api/cookie (hio_api_cookie): Middleware cookie perangkat dan ekstraktor DeviceId. Satu cookie i membawa pengidentifikasi panjang tetap dan tanggal penerbitan.
- api/captcha (hio_api_captcha): Ekstraktor kredensial untuk pengulangan kode verifikasi, mendekode base64url tanpa padding dari header c.
- api/gen (hio_api_gen / hio-api-gen): Alat baris perintah untuk pemindaian sintaks Rust dan pembuatan kode. Menggunakan clap_args untuk mengurai parameter, menghasilkan enumerasi Func inkremental yang stabil, dispatcher sisi server, modul penkodean/penyandian frontend, dan deklarasi tipe.
- api/js: Runtime sisi browser _.js. Menyediakan antrean penggabungan batch otomatis berbasis mikro-tugas, pemarsingan pembingkaian streaming, pengulangan kode verifikasi independen, dan hook kode status.

## Ergonomi Backend

### Definisi Antarmuka Nol-Makro Berbasis Konvensi Murni

Mengacu pada konvensi direktori [hpc](https://github.com/i18n-site/hpc), submodul publik di bawah direktori root dipindai untuk menghasilkan grup rute yang sesuai. Fungsi asinkron publik di dalam submodul diekspos langsung sebagai antarmuka, tanpa perlu menambahkan makro prosedural pada fungsi bisnis.

Misalnya, pemetaan direktori adalah sebagai berikut:

- pub mod pub_api di api/mod.rs diekspos sebagai modul rute gen::pub_api
- pub async fn signin di api/auth.rs diekspos sebagai antarmuka di bawah grup tersebut

Parameter dibedakan secara otomatis berdasarkan tipe pada tahap analisis sintaks:

- Primitif dan handle framework, termasuk &Ctx, SetCookie, SetHeader, dan StreamTx, tidak masuk ke dalam daftar parameter frontend.
- Ekstraktor secara seragam dideklarasikan melalui Ext, misalnya Ext(user): Ext<AuthUser>; tipe bisnis ditulis dengan jalur lengkap, seperti Ext<hio_srv_mw::Ip> atau Ext<hio_api_cookie::DeviceId>, dan diekstrak secara otomatis oleh konteks sisi server.
- Semua parameter lainnya dipetakan ke parameter input pemanggilan frontend sesuai urutan deklarasi, dan seluruhnya ditransmisikan dengan penkodean icode.

Contoh penulisan fungsi bisnis:

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// Pemanggilan uner: parameter generik kedua dapat dihilangkan jika tidak memerlukan tipe kesalahan kustom
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Ekstraktor kustom dan kesalahan bisnis bertipe kuat
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// Antarmuka penulisan header respons: jika tanda tangan mengandung SetCookie atau SetHeader, writes_head pada kode yang dihasilkan ditandai sebagai true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Mengembalikan kode status verifikasi dengan payload challenge opsional
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Kesalahan bisnis secara otomatis dikonversi menjadi frame kesalahan bertipe kuat melalui ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Pengiriman streaming sisi server: mengirimkan entri secara berkelanjutan melalui StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Jika klien terputus, send mengembalikan kesalahan, lalu segera keluar dan melepaskan tugas upstream
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Ekstraktor dan Cache Batch yang Sama

Pemanggilan konkuren dalam batch yang sama berbagi konteks permintaan Ctx. Setelah ekstraktor kustom mengimplementasikan Extract, hasilnya disimpan dalam cache thread-lokal berdasarkan TypeId di dalam batch yang sama, sehingga menghindari pemeriksaan ulang status login atau basis data oleh beberapa subpemanggilan konkuren.

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // Menghentikan subpemanggilan saat ini secara langsung dengan kode status framework
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Penghalang Header Tulis dan Eksekusi Konkuren

Header respons HTTP harus dikirim sebelum blok isi respons pertama. Jika tidak, sisi server tidak akan dapat lagi mengirimkan Set-Cookie.

Generator kode menghasilkan RpcHandler::writes_head(&self, func_id: u32) -> bool berdasarkan tanda tangan fungsi bisnis. Sisi server beralih mode output berdasarkan apakah batch mengandung panggilan penulisan header:

- Untuk batch biasa yang tidak berisi antarmuka penulisan header, middleware luar segera mengirimkan header respons HTTP setelah selesai menulis header. Subpemanggilan dieksekusi secara konkuren dan menulis kembali frame sesuai urutan penyelesaian.
- Khi batch menyertakan antarmuka write-head, semua sub-panggilan tetap dimulai secara konkuren, tetapi flush header respons HTTP ditahan sampai semua antarmuka write-head selesai; frame panggilan biasa yang selesai lebih awal disimpan sementara di buffer memori, saat antarmuka write-head terakhir selesai atau keluar lebih awal, header respons digabungkan dan segera dikirim, kemudian buffer dikosongkan dan output streaming langsung dilanjutkan.

### Perutean, Middleware, dan Startup

Perutean menggunakan perakitan generik berantai, mendukung koeksistensi perutean HTTP biasa dan perutean batch berkelompok; semua perutean dan middleware dikombinasikan secara monostatis pada saat kompilasi, tanpa overhead distribusi dinamis. Lapisan dibungkus dari dalam ke luar sesuai urutan registrasi, lapisan yang terdaftar lebih akhir berada di lapisan luar dan menerima permintaan terlebih dahulu.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grup publik: memasang middleware cookie identitas perangkat
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grup otentikasi: dapat memasang middleware independen sesuai kebutuhan sebelum digabungkan ke perutean utama
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Perutean HTTP biasa
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware lapisan luar publik
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cookie perangkat memerlukan aktivasi kredensial secara eksplisit untuk lintas domain
        .with_credential(true)
        // Header coba ulang captcha perlu diizinkan secara eksplisit
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

Lapisan bawah hio_srv::Server menyediakan titik masuk eksplisit untuk driver, yaitu Server::on(core, addr) dan Server::with_listener(listener); saat fitur h3 diaktifkan, melalui with_alt_svc dan serve_h3(app, h3_cfg), layanan HTTP/1.1, HTTP/2, dan HTTP/3 dapat dijalankan secara bersamaan pada port yang sama, berbagi satu set perutean, middleware, dan penanda penghentian yang sama.

### Middleware dan Alat Permintaan

Merujuk pada [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) dan [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) untuk diekstraksi menjadi middleware dan extractor lokal-thread. Cookie perangkat disediakan oleh `hio_api_cookie`, middleware HTTP umum disediakan oleh `hio_srv_mw`, dan kredensial captcha disediakan oleh `hio_api_captcha`:

- CookieI: hanya menggunakan satu cookie i, dengan nilai berupa identitas perangkat 16 byte ditambah tanggal penerbitan berformat empat karakter tetap; jika hilang atau tidak sah, byte acak dibuat dan dikodekan menjadi base64url untuk dikirim, atributnya HttpOnly, Secure, Path=/, Partitioned, masa berlaku ditetapkan hingga batas empat ratus hari.
- Pembaruan otomatis: jika tanggal penerbitan melebihi interval pembaruan default sekitar dua belas hari, atau berada di masa depan, cookie i yang sama dikirim ulang dengan tanggal penerbitan diperbarui; permintaan dalam interval tersebut tidak menulis header respons. Proksi tepi mengambil 22 karakter pertama sebagai kunci perutean yang stabil.
- Strategi domain: secara default menggunakan CookieDomain::AUTO_TLD untuk mengekstrak label domain utama dari akhir Host permintaan (jumlah label dapat disesuaikan melalui with_tld_level), juga mendukung CookieDomain::fixed untuk menentukan domain tetap atau CookieDomain::HOST_ONLY yang hanya berlaku untuk Host saat ini.
- RealIp: secara default tidak mempercayai header permintaan proksi; setelah memanggil .trusted(), alamat asli klien diurai sesuai urutan prioritas CF-Connecting-IP, X-Real-IP, X-Forwarded-For; jika tidak ditemukan atau kepercayaan tidak diaktifkan, beralih ke alamat ujung koneksi.
- CaptchaToken: membaca kredensial captcha base64url dari header permintaan coba ulang c dan menyuntikkannya ke konteks, untuk diverifikasi oleh antarmuka.
- Cors: mendukung CorsOrigin::Any, CorsOrigin::Echo, dan CorsOrigin::Fixed, secara otomatis mencegat pra-pemeriksaan OPTIONS dan mengembalikan 204; secara default hanya mengizinkan content-type, header captcha ditambahkan melalui allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: memverifikasi batas panjang byte badan permintaan pada tahap middleware, jika melebihi batas mengembalikan 413 Payload Too Large.
- TraceLog: saat target log Info terkait diaktifkan, mencatat metode, path, kode status, alamat ujung, dan waktu eksekusi mikrodetik untuk setiap permintaan.

## Protokol Kawat dan Kode Status

### Pembingkaian Permintaan dan Respons

Metode permintaan ditetapkan sebagai PUT, badan permintaan berupa satu CallLi yang dikodekan dengan icode:

- id_li: daftar nomor urutan panggilan, nomor urutan tidak berulang dalam batch yang sama
- func_li: daftar nomor enumerasi fungsi
- arg_li: daftar byte yang dikodekan icode untuk parameter masuk yang sesuai

Respons mengembalikan HTTP 200, di dalam aliran DATA pada HTTP/1.1 Transfer-Encoding: chunked atau HTTP/2 dan HTTP/3 menggunakan pembingkaian dengan panjang eksplisit, penguraian bersifat independen dari batas pemotongan paket lapisan transmisi:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Dalam batch yang sama, call_id yang berbeda ditulis kembali sesuai urutan penyelesaian aktual; antarmuka streaming sisi server akan mengirimkan beberapa frame StreamItem secara berurutan untuk call_id yang sama, lalu mengirimkan StreamEnd atau frame kesalahan. Jika call_id adalah 0, menandakan kesalahan tingkat batch seperti kegagalan dekode seluruh batch, jumlah atau ukuran melebihi batas.

### Definisi Kode Status

Lapisan bawah menggunakan u8 untuk menyatakan status satu panggilan, framework mencadangkan makna berikut:

- Ok: panggilan tunggal berhasil, payload berupa byte nilai balik dalam format icode
- StreamItem: pengiriman satu entri data secara streaming, payload berupa byte tipe entri dalam format icode
- StreamEnd: pengiriman streaming berakhir secara normal, payload kosong
- Err: kesalahan dikembalikan oleh lapisan bisnis, payload berupa byte tipe kesalahan antarmuka dalam format icode
- Captcha: memerlukan verifikasi manusia-mesin, payload berupa data tantangan captcha opsional
- NeedSignin: belum masuk atau status login telah kedaluwarsa
- NoPermission: izin tidak mencukupi
- RateLimit: memicu pembatasan laju
- MissFunc: nomor fungsi tidak ada atau telah dinonaktifkan
- ArgsInvalid: dekode badan permintaan, parameter masuk, atau header permintaan captcha gagal
- BatchLimit: jumlah panggilan atau ukuran payload dalam satu batch melebihi batas
- Internal: kesalahan internal yang tidak terduga di sisi server
- MiddlewareErr: middleware menolak atau eksekusi gagal

### Mekanisme Coba Ulang Captcha

Saat beberapa sub-panggilan konkuren memicu Captcha secara bersamaan, frontend tidak menggabungkan pop-up captcha, melainkan memicu fungsi captcha asinkron yang terdaftar oleh pengguna secara terpisah untuk setiap call_id, setelah kredensial diperoleh permintaan PUT dikirim ulang secara terpisah, dan kredensial base64url dibawa melalui header permintaan HTTP c langsung ke sisi server.

## Generasi Kode dan Evolusi Inkremental

### Pemindaian dan Parameter Perintah

Alat baris perintah mengurai parameter berdasarkan clap_args, memindai modul dan fungsi publik di bawah direktori kode sumber yang ditentukan:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parameter posisi: path direktori kode sumber API Rust (memuat mod.rs atau lib.rs)
- --rs: direktori output untuk enumerasi Rust, binding perutean, dan dispatcher yang dihasilkan
- --js: Direktori keluaran untuk kode enkripsi-dekripsi frontend, fungsi antarmuka, dan deklarasi tipe yang dihasilkan
- --runtime: Path untuk mengimpor runtime frontend dalam kode yang dihasilkan, defaultnya ./_.js
- --icode-pkg: Nama paket runtime dasar icode yang diimpor dalam kode yang dihasilkan, defaultnya @i18n.site/icode
- --bigint-type: Memetakan alias tipe yang ditentukan ke enkripsi-dekripsi BigInt (u64n atau i64n), mendukung pemisahan koma atau penyertaan berulang

### Pembuatan enumerasi stabil inkremental dan struktur parameter masuk

Setiap pemindaian akan membaca kembali file hasil yang sudah ada, lalu menyelaraskan nomor lama berdasarkan nama lengkap fungsi; fungsi baru diberi nomor secara berurutan, sedangkan fungsi yang dihapus dipertahankan nomornya dalam bentuk komentar dan tidak akan pernah digunakan kembali. Jika fungsi dengan nama yang sama dipulihkan di kemudian hari, nomor lamanya tetap dipakai untuk memastikan kompatibilitas protokol antarversi selama rilis bertahap dan restart panas:

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

Untuk parameter masuk fungsi bisnis selain parameter kerangka kerja, pemrosesan otomatis dilakukan berdasarkan aturan berikut:

- Jika tidak ada parameter bisnis, payload kosong langsung dikirim tanpa membuat struct tambahan.
- Jika satu-satunya parameter bisnis sudah berupa struct kustom, struct tersebut langsung digunakan kembali.
- Untuk satu parameter masuk skalar, kontainer, atau enumerasi, serta fungsi dengan banyak parameter, struct parameter masuk tersembunyi secara otomatis disintesis dalam file hasil agar dapat membawa catatan metadata icode, sehingga memudahkan penambahan parameter opsional di bagian akhir tanpa merusak kompatibilitas klien lama.
- Jika fungsi bisnis menerima parameter sebagai &str atau &[u8], struct parameter masuk yang dihasilkan secara otomatis menyertakan parameter lifetime dan melakukan dekode dengan meminjam data secara zero-copy dari buffer permintaan; parameter Option yang berurutan di bagian akhir secara otomatis diberi penanda nilai default icode.

### Pelacakan dan verifikasi keterjangkauan tipe

Scanner memulai dari tipe akar antarmuka yang diekspos oleh setiap rute, lalu menelusuri struct kustom, enumerasi, dan alias tipe yang dirujuk lintas modul dan workspace melalui parameter masuk, nilai kembali, entri StreamTx, serta error bisnis:

- Hanya tipe yang benar-benar dapat dijangkau oleh antarmuka yang akan dihasilkan; struktur data internal yang bersifat privat tidak akan diekspos ke frontend.
- Struct generik diuraikan menjadi instansiasi tunggal berdasarkan argumen konkret antarmuka; alias type secara otomatis ditembus dan dipetakan.
- Atribut skip dan default konstan pada field disinkronkan; jika nilai default berisi ekspresi kompleks yang tidak dapat dievaluasi secara statis, error akan dilaporkan pada tahap pemindaian.
- Untuk tipe integer yang memerlukan presisi enam puluh empat bit penuh, --bigint-type dapat digunakan untuk memetakan alias yang ditentukan ke enkripsi-dekripsi BigInt, sehingga kehilangan presisi akibat floating-point presisi ganda di browser dapat dihindari.
- Jika tipe kustom yang dapat dijangkau tidak memiliki turunan Encode atau Decode dari icode, scanner akan langsung menemukan path filenya dan melaporkan error.

### Struktur hasil JS dan penerusan komentar

Mengikuti gaya kompilasi statis [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), pembuatan kode frontend diimplementasikan sepenuhnya dengan Rust, tanpa memerlukan dependensi runtime Node atau Bun pada host:

- Struct dan tuple tetap menggunakan representasi array posisi yang ringkas. Pada saat kompilasi, kombinator bawaan yang digunakan berulang kali diekstraksi ke file bersama _e.js dan _d.js; tipe dengan tanda tangan yang sama secara otomatis diekspor ulang untuk digunakan kembali, lalu digabungkan secara on-demand oleh packer.
- Untuk setiap struct, objek konstanta indeks field juga dihasilkan secara sinkron. Hal ini mendukung dekonstruksi array sekaligus akses field berdasarkan nama lewat konstanta indeks, tanpa menambah overhead pembungkusan objek.
- Enumerasi tanpa payload menghasilkan objek konstanta integer bernama; enumerasi dengan payload menghasilkan union tuple yang dapat dibedakan. Enumerasi error bisnis dan struct secara otomatis diikat ke decoder error yang sesuai dengan pemanggilan terkait.
- Setiap file antarmuka mengimpor primitif pemanggilan dasar dari ./_.js, lalu secara otomatis mengikat nomor fungsi, encoder parameter masuk, decoder parameter keluar, dan decoder error.
- File deklarasi .d.ts lengkap juga dihasilkan secara sinkron, dengan memanfaatkan tuple bernama TypeScript untuk mempertahankan semua nama field, tipe konstanta indeks field, dan definisi varian enumerasi.
- Komentar dokumentasi dari kode sumber Rust diekstraksi dan diteruskan secara otomatis ke fungsi, parameter, struct, field, serta varian enumerasi yang dihasilkan dalam file .js dan .d.ts.

## Ergonomi frontend

### Konfigurasi runtime

Runtime frontend ./_.js mengekspor State, StatusError, serta hook konfigurasi lingkungan berikut:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Mengatur alamat dasar antarmuka atau awalan rute
setBase('/api')

// Opsional: menyesuaikan batas penggabungan (defaultnya maksimal enam puluh empat entri dan dua ratus lima puluh enam KiB per batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Mendaftarkan logika pop-up verifikasi kode asinkron; setiap pemicu dipanggil secara terpisah tanpa digabungkan
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Mendaftarkan hook kode status global; nilai kembali dapat digunakan untuk membatalkan langganan
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Pemanggilan bisnis dan penggabungan otomatis

Fungsi frontend yang dihasilkan bekerja sama dengan fungsi asinkron biasa. Runtime mengelola antrean pengiriman berdasarkan rute, dan mendukung penyertaan signal serta headers lewat parameter opsional di posisi terakhir:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Pemanggilan ke rute yang sama dalam event loop yang sama secara otomatis digabungkan menjadi satu PUT lewat microtask
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Field dapat diakses melalui dekonstruksi atau konstanta indeks struct, tanpa objek pembungkus tambahan
const [uid, name] = user
console.log(uid, name, user[User.name])

// Error bisnis bertipe kuat secara otomatis didekode lalu dilempar
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Kata sandi salah')
  }
}

// Penyerahan streaming dari server mengembalikan AsyncIterable, yang mendukung interupsi aktif lewat AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Halo', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Aturan penggabungan dan pengiriman langsung:

- Pemanggilan tunggal ke rute yang sama dimasukkan ke antrean, dan microtask untuk mengosongkan antrean dijadwalkan saat entri pertama masuk; jika jumlah entri atau ukuran byte terenkripsi mencapai batas, pengiriman segera dilakukan lebih awal.
- Pemanggilan ulang yang menyertakan header verifikasi kode c, payload superbesar yang melebihi batas byte per batch, serta pemanggilan streaming dari server secara otomatis melewati antrean penggabungan dan memulai permintaan PUT terpisah, sehingga pemanggilan singkat dalam batch yang sama tidak terputus secara keliru saat permintaan streaming dibatalkan di frontend.

## Cache sertifikat dinamis

Untuk skenario TLS dan QUIC dengan banyak domain, disediakan kontrak pemuatan sertifikat serta cache tanpa kunci berbasis satu core:

- Adaptasi penyimpanan yang terpisah: hio_cert_trait::CertLoader tidak mensyaratkan batasan Send, sehingga lapisan bawah dapat langsung memegang connection pool per-thread; load menerima SNI opsional (tanpa SNI dapat mengembalikan CertScope::Default), serta mendukung cakupan Exact dan Wildcard.
- Penggabungan dan penghapusan konkuren: hio_cert::CertStore dibagikan melalui Rc berbasis satu core. Pemuatan dingin untuk domain yang sama yang datang secara konkuren digabungkan menjadi satu pengambilan dari sumber dan dikontrol oleh timeout; didukung pula strategi penghapusan S3-FIFO dan LRU, cache negatif untuk hasil kosong dan error, serta pembersihan terjadwal di latar belakang.
- Penghapusan aman saat kedaluwarsa: ketika sertifikat kedaluwarsa terdeteksi, ExpiredCert yang berisi fingerprint SHA-256 sertifikat daun diteruskan ke CertLoader::remove, sehingga sertifikat baru tidak terhapus secara keliru dalam skenario perpanjangan konkuren.
- Penggunaan lintas protokol: CertStore yang sama menghasilkan dan menyimpan cache konfigurasi server TCP dan QUIC berdasarkan daftar ALPN yang telah dikonfigurasi melalui resolve_tcp dan resolve_quic, serta mengimplementasikan antarmuka SniResolve untuk terhubung langsung ke negosiasi TLS.

## Penutupan yang elegan dan restart tanpa gangguan

### Sinyal penghentian dan pengosongan koneksi

Sisi server memantau sinyal interupsi dan terminasi melalui hio_signal::ShutdownFlag (Server::with_shutdown_flag atau antarmuka Server::with_ctrl_c):

- Sebelumnya, begitu sinyal diterima, server segera menghentikan penerimaan koneksi baru, membangunkan koneksi jangka panjang yang menganggur lalu menutupnya; pada saat bersamaan, mengirimkan frame GOAWAY ke koneksi HTTP/2 dan HTTP/3 yang aktif untuk memberi tahu klien agar bermigrasi.
- Menunggu permintaan dalam perjalanan dan aliran aktif selesai secara alami dalam jendela drain_timeout; setelah timeout, membersihkan sisa koneksi secara teratur lalu keluar dari proses.

### Hot-restart Linux dan integrasi systemd

Untuk arsitektur event loop independen per-core di Linux, hot-restart tanpa kehilangan paket diwujudkan melalui kerja sama hio_restart dan hio_quic_dcid:

- Pembagian lalu lintas di level kernel dan migrasi TCP: setiap core kerja memantau port melalui SO_REUSEPORT; di Linux, KernelRouter membuat tabel pemetaan bersama dan memasang BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); setelah instans baru siap, generasi active_gen dialihkan agar koneksi baru masuk ke proses baru, didukung oleh net.ipv4.tcp_migrate_req untuk memigrasikan koneksi handshake yang belum diambil melalui accept.
- Perutean QUIC berbasis DCID: sisi server QUIC menyandikan versi magic, nomor generasi, dan nomor core kerja ke dalam pengidentifikasi koneksi target DcidRoute; selama jendela pembaruan, program eBPF mengirimkan paket handshake header panjang ke generasi baru, lalu mengirimkan paket data header pendek yang membawa generasi lama kembali ke core yang sesuai di proses lama, di mana proses lama mengikutsertakan pengiriman HTTP/3 GOAWAY untuk memandu klien bermigrasi.
- Alur kerja bersama systemd: unit layanan menggunakan mode Type=notify, di mana SdNotify melaporkan status Ready, Reloading, dan Stopping ke systemd, lalu menyerahkan deskriptor file tabel pemetaan BPF melalui Unix domain socket sebelum memberi tahu instans lama untuk mengosongkan koneksi.
- Penurunan tingkat untuk mesin pengembangan dan lingkungan terbatas: di macOS atau lingkungan tanpa izin CAP_BPF / CAP_NET_ADMIN, sistem secara otomatis beralih ke penyerahan deskriptor file pemantauan melalui SCM_RIGHTS pada Unix domain socket (handoff_listener), lalu mengosongkan koneksi dengan bantuan GOAWAY.
