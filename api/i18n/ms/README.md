# hio_api

Rangka kerja bersepadu untuk HTTP (HTTP/1.1, HTTP/2, HTTP/3), cache sijil dinamik dan pemprosesan berkelompok penstriman, berasaskan masa jalan asinkron tempatan bebenang hio dan pengekodan/penyahkodan binari berformat lajur [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Semua permintaan RPC menggunakan PUT secara seragam; input, output dan ralat perniagaan semuanya menggunakan pengekodan icode. Satu permintaan menyokong panggilan serentak berbilang saluran serta penolakan penstriman dari pelayan, dan melalui imbasan tanpa makro berasaskan konvensyen semata-mata, menjana secara automatik penjumlahan berperingkat dan modul panggilan bahagian pelayar.

## Matlamat reka bentuk

- Pelayan berbilang protokol yang disatukan: secara lalai menyediakan HTTP/1.1, dan mengaktifkan TLS, HTTP/2 serta QUIC dan HTTP/3 yang dibangunkan sepenuhnya mengikut keperluan ciri, sambil mendedahkan abstraksi penghalaan dan respons penstriman yang konsisten.
- Seni bina tanpa kunci berasaskan tempatan bebenang: meneruskan model gelung peristiwa eksklusif setiap teras hio; laluan panas tidak memperkenalkan kunci rentas teras, operasi atomik atau pembungkusan pengagihan dinamik, dan rantaian perisian tengah distabilkan pada masa kompilasi.
- Pemprosesan berkelompok dan penstriman berbilang saluran: menyokong pemasangan perisian tengah berasingan pada penghalaan; panggilan serentak pada penghalaan yang sama dibungkus menjadi satu penghantaran PUT, dilaksanakan secara serentak di pelayan dan ditulis semula melalui penstriman berbingkai eksplisit mengikut urutan siap, sambil turut menyokong penolakan berterusan dari pelayan untuk satu panggilan.
- Mekanisme penghadang pengepala: penjana kod mengimbas pada masa kompilasi sama ada tandatangan antara muka mengandungi SetCookie atau SetHeader, lalu menjana RpcHandler::writes_head. Pelayan menangguhkan pengeluaran pengepala respons sehingga semua panggilan pengepala selesai, kemudian menghantar pengepala secara terkumpul dan menyambung semula output penstriman.
- Cache sijil dinamik tanpa kunci pada satu teras: memuatkan dan menggabungkan sijil mengikut keperluan SNI, serta menyokong perkongsian wildcard dan panggilan balik tamat tempoh. Instans cache yang sama mengeluarkan konfigurasi pelayan TCP dan QUIC secara berasingan mengikut ALPN.
- Penjana kod tanpa makro berasaskan konvensyen semata-mata: menggunakan analisis sintaks Rust untuk mengimbas direktori yang dipersetujui dan fungsi asinkron yang didedahkan, mengekalkan penjumlahan fungsi dan pengagih yang stabil secara berperingkat dengan nombor yang tidak pernah diguna semula, serta menjana modul JS dengan pokok yang dipangkas mengikut keperluan dan pengisytiharan jenis lengkap selaras dengan [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Penggabungan berkelompok automatik tanpa gangguan dan cubaan semula kod pengesahan: masa jalan pelayar melaksanakan mikrotugasan mengikut penghalaan untuk menggabungkan panggilan secara automatik; panggilan penstriman pelayan dihantar secara berasingan dan boleh dibatalkan. Apabila kod status kod pengesahan dicetuskan, tetingkap timbul tidak digabungkan; setiap panggilan dihantar semula secara berasingan dan kredensial dihantar balik melalui pengepala permintaan.
- Mula semula tanpa gangguan dan penutupan terkawal: mengintegrasikan ShutdownFlag untuk mengosongkan tugas semasa penutupan, menyediakan proses mula semula panas tanpa kehilangan paket untuk Linux dengan sokongan systemd, meliputi migrasi TCP dan penghalaan teras QUIC berasaskan pengekodan DCID.

## Pembahagian modul

Direktori api hanya mengekalkan kit RPC peringkat atasan:

- api/core (hio_api_core): teras pemprosesan berkelompok penstriman berasaskan icode, mentakrifkan pembingkai respons eksplisit, kod status State, konteks permintaan Ctx dan pembacaan atribut, cache pengekstrak dalam kelompok yang sama, penghadang pengepala RpcHandler::writes_head serta StreamTx.
- api/cookie (hio_api_cookie): perisian tengah kuki peranti dan pengekstrak DeviceId; satu i Cookie membawa pengecam panjang tetap dan tarikh pengeluaran.
- api/captcha (hio_api_captcha): pengekstrak kredensial untuk cubaan semula kod pengesahan, menyahkod base64url tanpa padding dalam pengepala c.
- api/gen (hio_api_gen / hio-api-gen): alat baris perintah untuk imbasan sintaks Rust dan penjanaan kod, menganalisis parameter melalui clap_args, serta menghasilkan penjumlahan Func yang stabil secara berperingkat, pengagih pelayan, modul pengekodan/penyahkodan hadapan dan pengisytiharan jenis.
- api/js: masa jalan bahagian pelayar _.js, menyediakan baris giliran mikrotugasan untuk penggabungan automatik, penghuraian pembingkai penstriman, cubaan semula kod pengesahan secara berasingan dan cangkuk kod status.

## Ergonomi bahagian belakang

### Definisi antara muka tanpa makro berasaskan konvensyen semata-mata

Rujuk konvensyen direktori [hpc](https://github.com/i18n-site/hpc); imbas submodul awam di direktori akar untuk mendapatkan kumpulan penghalaan yang sepadan. Fungsi asinkron awam dalam submodul didedahkan terus sebagai antara muka, tanpa perlu meletakkan makro proses pada fungsi perniagaan.

Contohnya, pemetaan direktori adalah seperti berikut:

- pub mod pub_api dalam api/mod.rs didedahkan sebagai modul penghalaan gen::pub_api
- pub async fn signin dalam api/auth.rs didedahkan sebagai antara muka dalam kumpulan tersebut

Parameter dibezakan secara automatik semasa fasa analisis sintaks mengikut jenis:

- Primitif dan pemegang rangka kerja, termasuk &Ctx, SetCookie, SetHeader dan StreamTx, tidak dimasukkan ke dalam senarai parameter hadapan.
- Pengekstrak diisytiharkan secara seragam melalui Ext, contohnya Ext(user): Ext<AuthUser>; jenis perniagaan ditulis dengan laluan lengkap, seperti Ext<hio_srv_mw::Ip> atau Ext<hio_api_cookie::DeviceId>, dan diekstrak secara automatik oleh konteks pelayan.
- Semua parameter lain dipetakan kepada input panggilan hadapan mengikut urutan pengisytiharan, dan keseluruhan data dihantar menggunakan pengekodan icode.

Contoh penulisan fungsi perniagaan:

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

// Panggilan unari: parameter generik kedua boleh ditinggalkan jika tiada jenis ralat tersuai diperlukan
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Pengekstrak tersuai dan ralat perniagaan bertipe kuat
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

// Antara muka untuk menulis pengepala respons: tandatangan yang mengandungi SetCookie atau SetHeader akan ditanda sebagai true dalam writes_head yang dijana
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Mengembalikan kod status kod pengesahan bersama payload cabaran pilihan
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Ralat perniagaan ditukar secara automatik kepada bingkai ralat bertipe kuat melalui ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Penolakan penstriman pelayan: hantar entri secara berterusan melalui StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Apabila klien terputus, send mengembalikan ralat; keluar serta-merta dan bebaskan tugasan huluan
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Pengekstrak dan cache dalam kelompok yang sama

Panggilan serentak dalam kelompok yang sama berkongsi konteks permintaan Ctx. Selepas pengekstrak tersuai melaksanakan Extract, ia disimpan dalam cache konteks tempatan bebenang mengikut TypeId dalam kelompok yang sama, bagi mengelakkan subpanggilan serentak berulang kali menyemak status log masuk atau pangkalan data.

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
      // Hentikan subpanggilan semasa secara terus menggunakan kod status rangka kerja
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Penghadang pengepala dan pelaksanaan serentak

Pengepala respons HTTP mesti dihantar sebelum blok badan respons pertama; jika tidak, pelayan tidak lagi boleh menghantar Set-Cookie.

Penjana kod menjana RpcHandler::writes_head(&self, func_id: u32) -> bool berdasarkan tandatangan fungsi perniagaan. Pelayan menukar mod output mengikut sama ada kelompok tersebut mengandungi panggilan pengepala:

- Untuk kelompok biasa yang tidak mengandungi antara muka pengepala, perisian tengah luaran akan terus mengeluarkan pengepala respons HTTP selepas selesai menulis pengepala, manakala subpanggilan dilaksanakan secara serentak dan bingkai ditulis semula mengikut urutan siap.
- Apabila sesuatu kelompok mengandungi antara muka penulisan kepala, semua subpanggilan masih dimulakan secara serentak, tetapi pengepala respons HTTP ditangguhkan sehingga semua antara muka penulisan kepala selesai; bingkai panggilan biasa yang selesai lebih awal disimpan sementara dalam penimbal memori, dan apabila antara muka penulisan kepala terakhir selesai atau keluar lebih awal, pengepala respons digabungkan dan dihantar serta-merta, kemudian penimbal dikosongkan dan output penstriman terus disambung semula.

### Penghalaan, Perisian Tengah dan Permulaan

Penghalaan menggunakan pemasangan generik berantai, menyokong kewujudan bersama penghalaan HTTP biasa dan penghalaan pemprosesan kelompok; semua penghalaan dan perisian tengah digabungkan secara monostad semasa masa kompilasi, tanpa kos pengedaran dinamik. Lapisan dibalut dari dalam ke luar mengikut urutan pendaftaran, dengan lapisan yang didaftarkan kemudian berada di lapisan luar dan menerima permintaan terlebih dahulu.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Kelompok awam: pasang perisian tengah penanda aras peranti Cookie
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Kelompok pengesahan: boleh memasang perisian tengah bebas mengikut keperluan sebelum digabungkan ke dalam penghalaan utama
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Penghalaan HTTP biasa
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Perisian tengah lapisan luar awam
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cookie peranti merentasi domain perlu mengaktifkan kredential secara eksplisit
        .with_credential(true)
        // Pengepala cubaan semula kod pengesahan perlu dibenarkan secara eksplisit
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

Server hio_srv::Server peringkat bawah menyediakan titik masuk pemacu eksplisit Server::on(core, addr) dan Server::with_listener(listener); apabila ciri h3 diaktifkan, with_alt_svc dan serve_h3(app, h3_cfg) boleh digunakan untuk melayani HTTP/1.1, HTTP/2 dan HTTP/3 secara serentak pada port yang sama, berkongsi set penghalaan, perisian tengah dan penanda penutupan yang sama.

### Perisian Tengah dan Alat Permintaan

Rujuk [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) dan [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) untuk mengekstrak perisian tengah dan pengekstrak setempat bebenang. Cookie peranti disediakan oleh `hio_api_cookie`, perisian tengah HTTP umum disediakan oleh `hio_srv_mw`, dan kredential kod pengesahan disediakan oleh `hio_api_captcha`:

- CookieI: hanya menggunakan satu Cookie i, dengan nilai berupa penanda aras peranti 16 bait ditambah tarikh pengeluaran empat aksara panjang tetap; jika hilang atau tidak sah, bait rawak dijana dan ditukar kod kepada base64url untuk dihantar, dengan atribut HttpOnly, Secure, Path=/, Partitioned, dan tempoh sah ditetapkan kepada had maksimum empat ratus hari.
- Pembaharuan automatik: jika tarikh pengeluaran melebihi selang pembaharuan lalai kira-kira dua belas hari, atau berada pada masa hadapan, i yang sama dihantar semula dan tarikh pengeluaran dikemas kini; permintaan dalam selang tersebut tidak menulis pengepala respons. Proksi pinggir mengambil 22 aksara pertama sebagai kunci penghalaan yang stabil.
- Dasar domain: secara lalai menggunakan CookieDomain::AUTO_TLD untuk mengekstrak label domain utama di hujung Host permintaan (bilangan label boleh dilaraskan melalui with_tld_level), juga menyokong CookieDomain::fixed untuk menentukan domain tetap atau CookieDomain::HOST_ONLY yang hanya berkuat kuasa pada Host semasa.
- RealIp: secara lalai tidak mempercayai pengepala permintaan proksi; selepas memanggil .trusted(), ia menghurai alamat sebenar klien mengikut urutan keutamaan CF-Connecting-IP, X-Real-IP, X-Forwarded-For; jika tidak ditemui atau kepercayaan tidak diaktifkan, ia kembali kepada alamat hujung sambungan.
- CaptchaToken: membaca kredential kod pengesahan base64url dalam pengepala permintaan cubaan semula c dan menyuntiknya ke dalam konteks untuk disemak oleh antara muka.
- Cors: menyokong CorsOrigin::Any, CorsOrigin::Echo dan CorsOrigin::Fixed, secara automatik menyekat pra-pemeriksaan OPTIONS dan mengembalikan 204; secara lalai hanya membenarkan content-type, pengepala kod pengesahan ditambah melalui allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: mengesahkan had panjang bait badan permintaan pada peringkat perisian tengah, dan mengembalikan 413 Payload Too Large jika melebihi had.
- TraceLog: apabila sasaran log Info yang sepadan diaktifkan, ia merekodkan kaedah, laluan, kod status, alamat hujung dan masa penggunaan mikrosaat bagi setiap permintaan.

## Protokol Baris dan Kod Status

### Pembingkai Permintaan dan Respons

Kaedah permintaan ditetapkan kepada PUT, dan badan permintaan ialah CallLi tunggal yang dikodkan icode:

- id_li: senarai nombor siri panggilan, dengan nombor siri tidak berulang dalam kelompok yang sama
- func_li: senarai nombor enumerasi fungsi
- arg_li: senarai bait yang dikodkan icode bagi argumen masuk yang sepadan

Respons mengembalikan HTTP 200, dan menggunakan pembingkai panjang eksplisit dalam aliran DATA HTTP/1.1 Transfer-Encoding: chunked atau HTTP/2 dan HTTP/3; penghuraian tidak bergantung pada sempadan pemotongan paket lapisan penghantaran:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

call_id yang berbeza dalam kelompok yang sama ditulis balik mengikut urutan penyelesaian sebenar; antara muka penstriman pelayan akan menghantar beberapa bingkai StreamItem secara berterusan untuk call_id yang sama, dan akhirnya menghantar StreamEnd atau bingkai ralat. Apabila call_id ialah 0, ia menandakan ralat peringkat kelompok seperti kegagalan penyahkodan keseluruhan kelompok, atau jumlah atau saiz melebihi had.

### Definisi Kod Status

Peringkat bawah menggunakan u8 untuk mewakili status satu panggilan, dengan rangka kerja mengekalkan semantik berikut:

- Ok: panggilan unari berjaya, dengan payload berupa bait nilai pulangan icode
- StreamItem: penstriman satu data, dengan payload berupa bait jenis entri icode
- StreamEnd: penstriman berakhir secara normal, dengan payload kosong
- Err: ralat yang dikembalikan oleh lapisan perniagaan, dengan payload berupa bait jenis ralat antara muka icode
- Captcha: memerlukan pengesahan manusia-mesin, dengan payload berupa data cabaran kod pengesahan pilihan
- NeedSignin: tidak log masuk atau status log masuk telah tamat tempoh
- NoPermission: kebenaran tidak mencukupi
- RateLimit: mencetuskan pengehadan kadar
- MissFunc: nombor fungsi tidak wujud atau telah dinyahaktifkan
- ArgsInvalid: kegagalan penyahkodan badan permintaan, argumen masuk atau pengepala permintaan kod pengesahan
- BatchLimit: jumlah panggilan atau saiz payload dalam satu kelompok melebihi had
- Internal: ralat dalaman yang tidak dijangka pada pelayan
- MiddlewareErr: perisian tengah menolak atau gagal dilaksanakan

### Mekanisme Cubaan Semula Kod Pengesahan

Apabila beberapa subpanggilan serentak mencetuskan Captcha, bahagian hadapan tidak menggabungkan tetingkap timbul kod pengesahan, sebaliknya mencetuskan fungsi kod pengesahan asinkron yang didaftarkan oleh pengguna secara berasingan untuk setiap call_id. Selepas memperoleh kredential, ia menghantar semula permintaan PUT secara berasingan, dan membawa kredential base64url melalui pengepala permintaan HTTP c terus ke pelayan.

## Penjanaan Kod dan Evolusi Beransur-ansur

### Imbasan dan Parameter Arahan

Alat baris arahan menggunakan clap_args untuk menghurai parameter, dan mengimbas modul serta fungsi awam dalam direktori kod sumber yang ditentukan:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parameter kedudukan: laluan direktori kod sumber API Rust (mengandungi mod.rs atau lib.rs)
- --rs: direktori output bagi enumerasi Rust, ikatan penghalaan dan pengagih yang dijana
- --js：Direktori output untuk penyahkodan/pengekodan bahagian hadapan, fungsi antara muka dan pengisytiharan jenis yang dijana
- --runtime：Laluan untuk mengimport masa jalan bahagian hadapan dalam kod yang dijana, lalai ialah ./_.js
- --icode-pkg：Nama pakej masa jalan asas icode yang diimport dalam kod yang dijana, lalai ialah @i18n.site/icode
- --bigint-type：Memetakan alias jenis yang ditentukan kepada penyahkodan/pengekodan BigInt (u64n atau i64n), menyokong pemisahan koma atau penghantaran berulang

### Penjana enumerasi stabil secara inkremental dan struktur parameter masuk

Setiap kali imbasan dijalankan, fail yang telah dijana akan dibaca terlebih dahulu, dan nombor asal diselaraskan mengikut nama penuh fungsi; fungsi baharu akan diperuntukkan nombor secara berturutan, manakala fungsi yang telah dipadamkan akan dikekalkan sebagai komen dengan nombor sebagai penanda tempat dan tidak akan digunakan semula. Jika fungsi dengan nama yang sama dipulihkan pada masa hadapan, nombor asal akan terus digunakan untuk memastikan keserasian protokol antara versi semasa pelancaran beransur-ansur dan but semula panas:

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

Bagi parameter masuk fungsi perniagaan selain daripada parameter rangka kerja, pemprosesan automatik dilakukan mengikut peraturan berikut:

- Apabila tiada parameter perniagaan, muatan kosong dihantar terus tanpa menjana struktur tambahan.
- Apabila satu-satunya parameter perniagaan itu sendiri merupakan struktur tersuai, struktur tersebut akan digunakan semula secara terus.
- Bagi parameter masuk skalar tunggal, bekas atau enumerasi, serta fungsi dengan berbilang parameter, struktur parameter masuk tersembunyi akan disintesis secara automatik dalam fail yang dijana untuk membawa nota akhir metadata icode, memudahkan penambahan parameter pilihan di bahagian akhir pada masa hadapan tanpa menjejaskan keserasian klien lama.
- Jika fungsi perniagaan menerima parameter sebagai &str atau &[u8], struktur parameter masuk yang dijana akan secara automatik membawa parameter hayat dan meminjam serta menyahkod data secara salinan sifar daripada penimbal permintaan; parameter Option yang bersambung di bahagian akhir akan secara automatik ditambah dengan penanda nilai lalai icode.

### Penjejakan dan pengesahan kebolehcapaian jenis

Pemindai bermula daripada jenis akar antara muka yang didedahkan oleh setiap laluan, kemudian menjejaki struktur tersuai, enumerasi dan alias jenis yang dirujuk merentasi modul dan ruang kerja melalui parameter masuk, nilai pulangan, entri StreamTx dan ralat perniagaan:

- Hanya jenis yang benar-benar boleh dicapai oleh antara muka akan dijana; struktur data dalaman yang persendirian tidak akan didedahkan kepada bahagian hadapan.
- Struktur generik dikembangkan kepada keadaan tunggal mengikut argumen sebenar antara muka; alias type dipetakan secara automatik secara berstrata.
- Atribut skip dan default malar disegerakkan pada medan; jika nilai lalai mengandungi ungkapan kompleks yang tidak dapat dinilai pada peringkat statik, ralat akan dilaporkan semasa fasa imbasan.
- Untuk jenis integer yang memerlukan ketepatan enam puluh empat bit penuh, --bigint-type boleh digunakan untuk memetakan alias yang ditentukan kepada penyahkodan/pengekodan BigInt, bagi mengelakkan kehilangan ketepatan akibat titik apung berkewangan pelayar.
- Jika jenis tersuai yang boleh dicapai tidak mempunyai turunan Encode atau Decode icode, laluan fail akan dikenal pasti secara terus dan ralat dilaporkan semasa fasa imbasan.

### Struktur output JS dan penterusan komen

Merujuk kepada gaya kompilasi statik [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), penjanaan kod bahagian hadapan dilaksanakan sepenuhnya dalam Rust, tanpa memerlukan kebergantungan masa jalan hos seperti Node atau Bun:

- Struktur dan tupel terus menggunakan perwakilan tatasusunan kedudukan padat; komposisi asli yang digunakan berulang kali diekstrak semasa kompilasi ke dalam _e.js dan _d.js yang dikongsi, manakala jenis dengan tandatangan yang sama dieksport semula secara automatik untuk penggunaan semula, dan digabungkan dengan pengemas mengikut keperluan.
- Objek malar indeks medan dijana secara serentak untuk struktur, yang bukan sahaja menyokong penyusunan tatasusunan tetapi juga akses medan mengikut nama melalui indeks malar, tanpa kos pembungkusan objek tambahan.
- Enumerasi tanpa muatan dijana sebagai objek malar integer bernama; enumerasi dengan muatan dijana sebagai kesatuan tupel boleh bezakan; enumerasi ralat perniagaan dan struktur diikat secara automatik kepada penyahkod ralat bagi panggilan yang sepadan.
- Setiap fail antara muka mengimport primitif panggilan asas daripada ./_.js, dan secara automatik mengikat nombor fungsi, pengekod parameter masuk, penyahkod parameter keluar dan penyahkod ralat.
- Fail pengisytiharan .d.ts yang lengkap turut dijana, menggunakan tupel bernama TypeScript untuk mengekalkan semua nama medan, jenis malar indeks medan dan definisi varian enumerasi.
- Komen dokumentasi daripada kod sumber Rust diekstrak dan diteruskan secara automatik ke fungsi, parameter, struktur, medan dan varian enumerasi dalam fail .js dan .d.ts yang dijana.

## Ergonomi bahagian hadapan

### Konfigurasi masa jalan

Masa jalan bahagian hadapan ./_.js mengeksport State, StatusError dan cangkuk konfigurasi persekitaran berikut:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Tetapkan alamat asas antara muka atau awalan laluan
setBase('/api')

// Pilihan: Laraskan had penggugusan (lalai: maksimum enam puluh empat entri dan dua ratus lima puluh enam KiB setiap gugusan)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Daftar logik tetingkap timbul pengesahan kod segerak, dipanggil secara berasingan setiap kali dicetuskan tanpa digabungkan
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Daftar cangkuk kod status global, nilai pulangan boleh digunakan untuk membatalkan langganan
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Panggilan perniagaan dan penggugusan automatik

Fungsi bahagian hadapan yang dijana berfungsi sama seperti fungsi segerak biasa. Masa jalan mengekalkan baris giliran untuk dihantar mengikut laluan, dan menyokong penghantaran signal serta headers melalui parameter pilihan di hujung:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Panggilan ke laluan yang sama dalam gelung peristiwa yang sama akan digabungkan secara automatik menjadi satu PUT melalui tugas mikro
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Medan boleh diakses melalui penyusunan atau indeks malar struktur, tanpa objek pembungkusan tambahan
const [uid, name] = user
console.log(uid, name, user[User.name])

// Ralat perniagaan bertipe kuat dinyahkod dan dilontarkan secara automatik
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Kata laluan salah')
  }
}

// Tolakan penstriman pelayan mengembalikan AsyncIterable, menyokong gangguan aktif melalui AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hai', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Peraturan penggugusan dan penghantaran terus:

- Panggilan tunggal ke laluan yang sama dimasukkan ke dalam baris giliran, dan tugas mikro dijadualkan untuk mengosongkan baris giliran secara serentak apabila entri pertama ditambah; jika bilangan entri atau saiz bait yang disandikan mencapai had, ia akan dihantar lebih awal dengan serta-merta.
- Panggilan cubaan semula yang membawa pengepala pengesahan kod c, muatan besar yang melebihi had bait setiap gugusan, serta panggilan penstriman pelayan akan memintas baris giliran penggugusan dan memulakan permintaan PUT secara berasingan, untuk mengelakkan gangguan tidak sengaja terhadap panggilan pendek dalam gugusan yang sama apabila permintaan penstriman dibatalkan di bahagian hadapan.

## Cache sijil dinamik

Untuk senario TLS dan QUIC berbilang domain, ia menyediakan kontrak pemuatan sijil dan cache tanpa kunci berteras tunggal:

- Pemisahan dan penyesuaian storan
- Penggabungan serentak dan penyingkiran: hio_cert::CertStore dikongsi melalui Rc teras tunggal; pemuatan sejuk domain yang sama yang tiba secara serentak digabungkan menjadi satu permintaan sumber asal dan dikawal masa tamat; menyokong strategi penyingkiran S3-FIFO dan LRU, cache negatif untuk hasil kosong dan ralat, serta pembersihan berjadual di latar belakang.
- Pemadaman selamat selepas tamat tempoh: Apabila sijil tamat tempoh dikesan, ExpiredCert yang mengandungi cap jari SHA-256 sijil daun dihantar ke CertLoader::remove bagi mengelakkan pemadaman tersilap sijil baharu dalam senario pembaharuan serentak.
- Penggunaan semula rentas protokol: CertStore yang sama melalui resolve_tcp dan resolve_quic masing-masing menjana dan menyimpan dalam cache konfigurasi pelayan TCP dan QUIC mengikut senarai ALPN yang dikonfigurasi, serta melaksanakan antara muka SniResolve untuk sambungan langsung ke jabat tangan TLS.

## Penutupan rapi dan pemulaan semula tanpa gangguan

### Isyarat berhenti dan pengosongan sambungan

Pelayan memantau isyarat gangguan dan penamatan melalui hio_signal::ShutdownFlag (Server::with_shutdown_flag atau antara muka Server::with_ctrl_c):

- Sebaik sahaja isyarat diterima, pelayan segera menghentikan penerimaan sambungan baharu, membangunkan sambungan panjang yang tidak aktif dan menutupnya; pada masa yang sama, ia menghantar bingkai GOAWAY kepada sambungan HTTP/2 dan HTTP/3 yang aktif untuk memaklumkan klien supaya berpindah.
- Menunggu sehingga permintaan yang sedang diproses dan aliran aktif selesai secara semula jadi dalam tetingkap drain_timeout; selepas tamat tempoh, sambungan yang tinggal ditarik balik secara teratur dan proses ditamatkan.

### But semula panas Linux dan kerjasama dengan systemd

Untuk seni bina gelung peristiwa bebas bagi setiap teras Linux, but semula panas tanpa kehilangan paket dicapai melalui kerjasama antara hio_restart dan hio_quic_dcid:

- Pengasingan teras dan penghijrahan TCP: Setiap teras kerja memantau port melalui SO_REUSEPORT; di bawah Linux, KernelRouter mencipta jadual pemetaan kongsi dan memasang BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); selepas instans baharu sedia, ia menukar generasi active_gen supaya sambungan baharu memasuki proses baharu, dan bekerjasama dengan net.ipv4.tcp_migrate_req untuk menghijrahkan sambungan jabat tangan yang belum diterima.
- Penghalaan QUIC berasaskan DCID: Pelayan QUIC mengekodkan nombor versi magik, nombor generasi dan nombor teras kerja ke dalam pengenal pasti sambungan sasaran DcidRoute; dalam tetingkap naik taraf, program eBPF menghantar paket jabat tangan kepala panjang ke generasi baharu, manakala paket data kepala pendek yang membawa generasi lama dihantar kembali ke teras yang sepadan dalam proses lama; proses lama kemudiannya mengeluarkan HTTP/3 GOAWAY untuk memandu klien berpindah.
- Aliran kerjasama systemd: Unit perkhidmatan menggunakan mod Type=notify, di mana SdNotify melaporkan status Ready, Reloading dan Stopping kepada systemd, dan menyerahkan deskriptor fail jadual pemetaan BPF melalui soket domain Unix sebelum memaklumkan instans lama untuk mengosongkan sumber.
- Penurunan taraf untuk mesin pembangunan dan persekitaran terhad: Pada macOS atau dalam persekitaran yang kekurangan kebenaran CAP_BPF / CAP_NET_ADMIN, sistem secara automatik menurunkan taraf kepada penyerahan deskriptor fail pemantauan melalui SCM_RIGHTS soket domain Unix (handoff_listener), dan melengkapkan pengosongan sambungan dengan GOAWAY.
