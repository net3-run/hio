# hio_api

Một framework thống nhất cho HTTP (HTTP/1.1, HTTP/2, HTTP/3), bộ nhớ đệm chứng chỉ động và xử lý theo lô dạng luồng, dựa trên môi trường chạy bất đồng bộ cục bộ luồng hio và bộ mã hóa/giải mã nhị phân dạng cột [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Các yêu cầu RPC đều sử dụng PUT, đầu vào, đầu ra và lỗi nghiệp vụ đều được mã hóa bằng icode. Một yêu cầu duy nhất hỗ trợ nhiều cuộc gọi đồng thời và đẩy luồng từ phía máy chủ, đồng thời tự động tạo bản liệt kê tăng dần và mô-đun gọi phía trình duyệt thông qua quét quy ước thuần túy không macro.

## Mục tiêu thiết kế

- Máy chủ đa giao thức thống nhất: Mặc định cung cấp HTTP/1.1, kích hoạt TLS, HTTP/2 và QUIC, HTTP/3 tự phát triển hoàn toàn theo nhu cầu thông qua các tính năng, đồng thời cung cấp trừu tượng hóa nhất quán về định tuyến và phản hồi dạng luồng.
- Kiến trúc không khóa cục bộ luồng: Tiếp tục sử dụng mô hình vòng lặp sự kiện độc quyền cho mỗi nhân của hio, không đưa vào khóa liên nhân, thao tác nguyên tử và đóng gói phân phối động trong đường dẫn nóng, chuỗi middleware được đơn hình hóa tại thời điểm biên dịch.
- Xử lý theo lô theo nhóm và luồng đa kênh: Hỗ trợ gắn middleware độc lập trên các định tuyến, các cuộc gọi đồng thời trên cùng một định tuyến được đóng gói thành một yêu cầu PUT duy nhất, máy chủ thực thi đồng thời và ghi trả về dạng luồng theo thứ tự hoàn thành thông qua phân khung tường minh, đồng thời hỗ trợ máy chủ đẩy liên tục cho một cuộc gọi duy nhất.
- Cơ chế rào cản ghi đầu: Trình tạo mã quét chữ ký giao diện tại thời điểm biên dịch để xem có chứa SetCookie hoặc SetHeader hay không và tạo ra RpcHandler::writes_head. Máy chủ tạm hoãn đẩy tiêu đề phản hồi cho đến khi tất cả các cuộc gọi ghi đầu kết thúc, sau đó hợp nhất và gửi tiêu đề khi đã sẵn sàng, rồi tiếp tục đầu ra dạng luồng.
- Bộ nhớ đệm chứng chỉ động không khóa trên một nhân: Tải và hợp nhất các yêu cầu đồng thời theo nhu cầu dựa trên SNI, hỗ trợ chia sẻ ký tự đại diện và callback hết hạn. Cùng một thực thể bộ nhớ đệm xuất cấu hình máy chủ TCP và QUIC riêng biệt theo ALPN.
- Tạo mã quy ước thuần túy không macro: Sử dụng phân tích cú pháp Rust để quét các thư mục theo quy ước và các hàm bất đồng bộ công khai, duy trì bản liệt kê hàm và bộ phân phối tăng dần với số thứ tự không bao giờ tái sử dụng, đồng thời tạo các mô-đun JS có thể loại bỏ theo nhu cầu và khai báo kiểu đầy đủ dựa trên [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Hợp lô tự động không cảm nhận và thử lại mã xác minh: Môi trường chạy trình duyệt thực thi các vi tác vụ theo định tuyến để tự động hợp lô, các cuộc gọi dạng luồng phía máy chủ được gửi độc lập và hỗ trợ hủy; khi kích hoạt mã trạng thái mã xác minh, không hợp nhất cửa sổ bật lên, mà thực hiện lại từng cuộc gọi độc lập và truyền lại thông tin xác thực qua tiêu đề yêu cầu.
- Khởi động lại không gián đoạn và tắt máy một cách thanh lịch: Tích hợp ShutdownFlag để dọn dẹp khi dừng hệ thống, cung cấp quy trình khởi động lại nóng không mất gói cho Linux kết hợp với systemd, bao gồm cả di chuyển TCP và định tuyến nhân QUIC dựa trên mã hóa DCID.

## Phân chia mô-đun

Thư mục api chỉ giữ lại các bộ RPC cấp cao:

- api/core (hio_api_core): Nhân xử lý theo lô dạng luồng dựa trên icode, định nghĩa phân khung phản hồi tường minh, mã trạng thái State, ngữ cảnh yêu cầu Ctx và đọc thuộc tính, bộ nhớ đệm trích xuất cùng lô, rào cản ghi đầu RpcHandler::writes_head và StreamTx.
- api/cookie (hio_api_cookie): Middleware Cookie thiết bị và bộ trích xuất DeviceId, một Cookie i duy nhất mang theo định danh có độ dài cố định và ngày phát hành.
- api/captcha (hio_api_captcha): Bộ trích xuất thông tin xác thực để thử lại mã xác minh, giải mã base64url không có padding trong tiêu đề c.
- api/gen (hio_api_gen / hio-api-gen): Công cụ dòng lệnh quét phân tích cú pháp Rust và tạo mã, phân tích các tham số dựa trên clap_args, tạo ra bản liệt kê Func ổn định tăng dần, bộ phân phối phía máy chủ, mô-đun mã hóa/giải mã phía trước và khai báo kiểu.
- api/js: Môi trường chạy phía trình duyệt _.js, cung cấp hàng đợi hợp lô vi tác vụ tự động, phân tích phân khung dạng luồng, thử lại mã xác minh độc lập và các hook mã trạng thái.

## Công thái học phía backend

### Định nghĩa giao diện quy ước thuần túy không macro

Tham khảo quy ước thư mục của [hpc](https://github.com/i18n-site/hpc), quét các mô-đun con công khai trong thư mục gốc sẽ tương ứng với các nhóm định tuyến, các hàm bất đồng bộ công khai trong mô-đun con được phơi bày trực tiếp làm giao diện, không cần gắn macro quy trình lên các hàm nghiệp vụ.

Ví dụ, ánh xạ thư mục như sau:

- pub mod pub_api trong api/mod.rs được phơi bày thành mô-đun định tuyến gen::pub_api
- pub async fn signin trong api/auth.rs được phơi bày thành giao diện trong nhóm đó

Các tham số được phân biệt tự động trong giai đoạn phân tích cú pháp dựa trên kiểu:

- Các nguyên ngữ và trình xử lý của framework, bao gồm &Ctx, SetCookie, SetHeader và StreamTx, không được đưa vào danh sách tham số phía trước.
- Các bộ trích xuất đều được khai báo thông qua Ext, ví dụ Ext(user): Ext<AuthUser>; các kiểu nghiệp vụ được viết đầy đủ đường dẫn, như Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>, và được ngữ cảnh máy chủ tự động trích xuất.
- Tất cả các tham số còn lại được ánh xạ thành tham số đầu vào cho cuộc gọi phía trước theo thứ tự khai báo, và toàn bộ được truyền đi bằng mã hóa icode.

Ví dụ về cách viết hàm nghiệp vụ:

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

// Gọi một tham số: bỏ qua tham số generic thứ hai khi không cần định nghĩa kiểu lỗi tùy chỉnh
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Bộ trích xuất tùy chỉnh và lỗi nghiệp vụ có kiểu mạnh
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

// Giao diện ghi tiêu đề phản hồi: nếu chữ ký chứa SetCookie hoặc SetHeader, sẽ được đánh dấu là true trong writes_head của mã được tạo
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Trả về mã trạng thái mã xác minh kèm theo payload challenge tùy chọn
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Lỗi nghiệp vụ được tự động chuyển đổi thành khung lỗi có kiểu mạnh thông qua ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Đẩy luồng phía máy chủ: gửi các mục liên tục thông qua StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Khi client ngắt kết nối, send trả về lỗi, ngay lập tức thoát và giải phóng tác vụ upstream
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Bộ trích xuất và bộ nhớ đệm cùng lô

Các cuộc gọi đồng thời trong cùng một lô chia sẻ ngữ cảnh yêu cầu Ctx. Sau khi bộ trích xuất tùy chỉnh triển khai Extract, nó sẽ được lưu vào bộ nhớ đệm cục bộ luồng theo TypeId trong cùng lô, tránh việc các cuộc gọi con đồng thời phải truy vấn lại trạng thái đăng nhập hoặc cơ sở dữ liệu.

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
      // Ngắt ngay cuộc gọi con hiện tại bằng mã trạng thái của framework
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Rào cản ghi đầu và thực thi đồng thời

Tiêu đề phản hồi HTTP phải được gửi trước khối dữ liệu phản hồi đầu tiên, nếu không máy chủ không thể gửi thêm Set-Cookie.

Trình tạo mã tạo ra RpcHandler::writes_head(&self, func_id: u32) -> bool dựa trên chữ ký của hàm nghiệp vụ. Máy chủ chuyển đổi chế độ đầu ra tùy thuộc vào việc lô có chứa cuộc gọi ghi đầu hay không:

- Đối với lô thông thường không chứa giao diện ghi đầu, middleware bên ngoài sẽ đẩy tiêu đề phản hồi HTTP ngay sau khi viết xong tiêu đề, các cuộc gọi con được thực thi đồng thời và ghi trả về các khung theo thứ tự hoàn thành.
- Khi một lô chứa các giao diện ghi header, tất cả các lệnh gọi con vẫn được khởi chạy đồng thời, nhưng việc flush header phản hồi HTTP sẽ bị tạm hoãn cho đến khi tất cả các giao diện ghi header hoàn tất; các frame của lệnh gọi thông thường hoàn tất trước sẽ được tạm lưu trong bộ đệm bộ nhớ. Khi giao diện ghi header cuối cùng hoàn tất hoặc thoát sớm, các header phản hồi sẽ được hợp nhất và gửi ngay, sau đó bộ đệm được xả hết và đầu ra dạng luồng trực tiếp được khôi phục.

### Định tuyến, middleware và khởi động

Định tuyến sử dụng cơ chế lắp ráp generic theo chuỗi, cho phép các route HTTP thông thường và route xử lý lô theo nhóm cùng tồn tại; tất cả các route và middleware đều được kết hợp bằng đơn hình hóa tại thời gian biên dịch, không phát sinh chi phí phân phối động. Các lớp được bao bọc từ trong ra ngoài theo thứ tự đăng ký; lớp đăng ký sau nằm ở bên ngoài và nhận yêu cầu đầu tiên.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Nhóm công khai: gắn middleware Cookie định danh thiết bị
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Nhóm xác thực: có thể gắn các middleware độc lập theo nhu cầu rồi hợp nhất vào route chính
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Route HTTP thông thường
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware lớp ngoài dùng chung
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cookie thiết bị dùng cross-origin cần bật credentials một cách tường minh
        .with_credential(true)
        // Header thử lại CAPTCHA cần được cho phép một cách tường minh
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

hio_srv::Server ở tầng dưới cung cấp các điểm vào tường minh để điều khiển máy chủ là Server::on(core, addr) và Server::with_listener(listener); khi bật tính năng h3, có thể dùng with_alt_svc và serve_h3(app, h3_cfg) để phục vụ đồng thời HTTP/1.1, HTTP/2 và HTTP/3 trên cùng một cổng, dùng chung một bộ route, middleware và cờ dừng máy chủ.

### Middleware và tiện ích yêu cầu

Dựa trên [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) và [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) để xây dựng middleware và bộ trích xuất cục bộ theo luồng. Cookie thiết bị do `hio_api_cookie` cung cấp, middleware HTTP dùng chung do `hio_srv_mw` cung cấp, còn thông tin xác thực CAPTCHA do `hio_api_captcha` cung cấp:

- CookieI: chỉ sử dụng một cookie i, có giá trị gồm định danh thiết bị 16 byte và ngày phát hành có độ dài cố định bốn ký tự; nếu bị thiếu hoặc không hợp lệ, hệ thống sẽ tạo các byte ngẫu nhiên, mã hóa thành base64url rồi gửi xuống, với các thuộc tính HttpOnly, Secure, Path=/, Partitioned và thời hạn hiệu lực tối đa 400 ngày.
- Tự động gia hạn: nếu ngày phát hành đã vượt quá khoảng gia hạn mặc định khoảng mười hai ngày hoặc nằm trong tương lai, hệ thống sẽ phát hành lại cùng cookie i và cập nhật ngày phát hành; các yêu cầu trong khoảng gia hạn sẽ không ghi header phản hồi. Proxy biên lấy 22 ký tự đầu tiên làm khóa định tuyến ổn định.
- Chính sách tên miền: mặc định dùng CookieDomain::AUTO_TLD để trích xuất các nhãn miền chính ở cuối dựa trên Host của yêu cầu (có thể điều chỉnh số lượng nhãn bằng with_tld_level), đồng thời cũng hỗ trợ CookieDomain::fixed để chỉ định tên miền cố định hoặc CookieDomain::HOST_ONLY để chỉ áp dụng cho Host hiện tại.
- RealIp: mặc định không tin cậy các header yêu cầu của proxy; sau khi gọi .trusted(), hệ thống sẽ phân giải địa chỉ thực của client theo thứ tự ưu tiên CF-Connecting-IP, X-Real-IP, X-Forwarded-For; nếu không tìm thấy hoặc chưa bật chế độ tin cậy, hệ thống sẽ quay về địa chỉ đối tác của kết nối.
- CaptchaToken: đọc thông tin xác thực CAPTCHA dạng base64url trong header yêu cầu thử lại c và chèn vào ngữ cảnh để giao diện kiểm tra.
- Cors: hỗ trợ CorsOrigin::Any, CorsOrigin::Echo và CorsOrigin::Fixed, tự động chặn yêu cầu preflight OPTIONS và trả về 204; mặc định chỉ cho phép content-type, header mã xác minh được bổ sung thông qua allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: kiểm tra giới hạn độ dài byte của thân yêu cầu ở giai đoạn middleware, nếu vượt quá sẽ trả về 413 Payload Too Large.
- TraceLog: khi bật đích log Info tương ứng, ghi lại phương thức, đường dẫn, mã trạng thái, địa chỉ đối tác và thời gian xử lý tính bằng micro giây của mỗi yêu cầu.

## Giao thức đường truyền và mã trạng thái

### Phân frame yêu cầu và phản hồi

Phương thức yêu cầu cố định là PUT, thân yêu cầu là một CallLi duy nhất được mã hóa bằng icode:

- id_li: danh sách số thứ tự lệnh gọi, các số thứ tự trong cùng một lô không trùng nhau
- func_li: danh sách số hiệu enum của hàm
- arg_li: danh sách byte được mã hóa bằng icode của các tham số đầu vào tương ứng

Phản hồi trả về HTTP 200, sử dụng cơ chế phân frame có độ dài tường minh bên trong Transfer-Encoding: chunked của HTTP/1.1 hoặc luồng DATA của HTTP/2, HTTP/3; việc phân tích cú pháp không phụ thuộc vào ranh giới chia gói của tầng truyền tải:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Trong cùng một lô, các call_id khác nhau được ghi trả theo thứ tự hoàn tất thực tế; giao diện dạng luồng phía máy chủ sẽ phát liên tiếp nhiều frame StreamItem cho cùng một call_id, cuối cùng gửi StreamEnd hoặc frame lỗi. Khi call_id bằng 0, điều đó biểu thị lỗi framework ở cấp lô, chẳng hạn như giải mã toàn bộ lô thất bại, số lượng hoặc dung lượng vượt quá giới hạn.

### Định nghĩa mã trạng thái

Tầng dưới dùng u8 để biểu thị trạng thái của từng lệnh gọi, framework dành riêng các ngữ nghĩa sau:

- Ok: lệnh gọi unary thành công, tải trọng là các byte icode của giá trị trả về
- StreamItem: đẩy một mục dữ liệu theo luồng, tải trọng là các byte icode của kiểu mục
- StreamEnd: quá trình đẩy dữ liệu theo luồng kết thúc bình thường, tải trọng rỗng
- Err: tầng nghiệp vụ trả về lỗi, tải trọng là các byte icode của kiểu lỗi giao diện
- Captcha: cần xác minh con người, tải trọng là dữ liệu thử thách CAPTCHA tùy chọn
- NeedSignin: chưa đăng nhập hoặc trạng thái đăng nhập đã hết hiệu lực
- NoPermission: không đủ quyền
- RateLimit: đã kích hoạt giới hạn tốc độ
- MissFunc: số hiệu hàm không tồn tại hoặc đã ngừng cung cấp
- ArgsInvalid: giải mã thân yêu cầu, tham số đầu vào hoặc header yêu cầu CAPTCHA thất bại
- BatchLimit: số lượng lệnh gọi hoặc dung lượng tải trọng của một lô vượt quá giới hạn
- Internal: lỗi nội bộ không lường trước của máy chủ
- MiddlewareErr: middleware từ chối hoặc thực thi thất bại

### Cơ chế thử lại CAPTCHA

Khi nhiều lệnh gọi con đồng thời kích hoạt Captcha, front-end không hợp nhất các cửa sổ CAPTCHA bật lên mà kích hoạt độc lập hàm CAPTCHA bất đồng bộ do người dùng đăng ký cho từng call_id; sau khi nhận được thông tin xác thực, hệ thống sẽ gửi lại riêng một yêu cầu PUT và mang thông tin xác thực base64url trong header yêu cầu HTTP c để gửi trực tiếp đến máy chủ.

## Tạo mã và phát triển tăng dần

### Quét mã nguồn và tham số lệnh

Công cụ dòng lệnh phân tích tham số dựa trên clap_args, quét các module và hàm công khai trong thư mục mã nguồn được chỉ định:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Tham số vị trí: đường dẫn đến thư mục mã nguồn Rust API (chứa mod.rs hoặc lib.rs)
- --rs: thư mục đầu ra chứa các enum Rust, ràng buộc route và bộ phân phối được tạo
- --js: thư mục đầu ra cho mã hóa/giải mã frontend, hàm giao diện và khai
- --runtime: đường dẫn để nhập runtime phía front-end trong mã được tạo, mặc định là ./_.js
- --icode-pkg: tên gói runtime nền tảng icode được nhập trong mã được tạo, mặc định là @i18n.site/icode
- --bigint-type: ánh xạ các bí danh kiểu được chỉ định sang mã hóa/giải mã BigInt (u64n hoặc i64n), hỗ trợ phân tách bằng dấu phẩy hoặc truyền lặp lại

### Tạo enum ổn định tăng dần và cấu trúc tham số đầu vào

Mỗi lần quét sẽ đọc trước các tệp đã tạo, căn chỉnh số thứ tự gốc theo tên đầy đủ của hàm; các hàm mới được gán số thứ tự kế tiếp, các hàm đã xóa được giữ lại số thứ tự dưới dạng chú thích và không bao giờ tái sử dụng. Nếu sau này khôi phục lại hàm cùng tên, sẽ tiếp tục sử dụng số thứ tự cũ, đảm bảo giao thức giữa các phiên bản trước và sau tương thích trong quá trình phát hành canary và khởi động lại nóng:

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

Đối với các tham số đầu vào của hàm nghiệp vụ ngoài các tham số khung, tự động xử lý theo các quy tắc sau:

- Khi không có tham số nghiệp vụ nào, gửi trực tiếp payload rỗng mà không tạo thêm struct.
- Nếu tham số nghiệp vụ duy nhất đã là struct tùy chỉnh, trực tiếp tái sử dụng struct đó.
- Các tham số đầu vào vô hướng, container hoặc enum đơn lẻ, cũng như các hàm đa tham số, đều tự động tổng hợp struct tham số đầu vào ẩn trong tệp được tạo để mang theo chú thích siêu dữ liệu icode, giúp dễ dàng thêm các tham số tùy chọn ở phần cuối sau này mà không phá vỡ tính tương thích với client cũ.
- Nếu hàm nghiệp vụ nhận tham số dạng &str hoặc &[u8], struct tham số đầu vào được tạo sẽ tự động mang theo tham số vòng đời và giải mã bằng cách mượn từ bộ đệm yêu cầu mà không sao chép; các tham số Option liên tiếp ở phần cuối sẽ tự động được gắn thêm cờ giá trị mặc định icode.

### Theo dõi và xác minh khả năng truy cập của kiểu

Bộ quét bắt đầu từ các kiểu gốc giao diện được phơi bày bởi từng route, sau đó theo dõi xuống các struct tùy chỉnh, enum và bí danh kiểu được tham chiếu giữa các module và không gian làm việc thông qua tham số đầu vào, giá trị trả về, mục StreamTx và lỗi nghiệp vụ:

- Chỉ tạo các kiểu mà giao diện thực sự có thể truy cập; các cấu trúc dữ liệu riêng tư bên trong sẽ không được phơi bày ra phía front-end.
- Các struct generic được mở rộng đơn thái dựa trên tham số thực tế của giao diện; bí danh type tự động được ánh xạ xuyên suốt.
- Đồng bộ các thuộc tính skip và default hằng số trên các trường; nếu giá trị mặc định chứa biểu thức phức tạp không thể tính toán ở phía tĩnh thì sẽ báo lỗi trong quá trình quét.
- Đối với các kiểu số nguyên cần độ chính xác đầy đủ 64 bit, hỗ trợ ánh xạ các bí danh được chỉ định sang mã hóa/giải mã BigInt thông qua --bigint-type, nhằm tránh mất độ chính xác do số dấu phẩy động hai lần trên trình duyệt.
- Nếu các kiểu tùy chỉnh có thể truy cập thiếu derive Encode hoặc Decode của icode, giai đoạn quét sẽ xác định trực tiếp đường dẫn tệp và báo lỗi.

### Cấu trúc sản phẩm JS và truyền xuyên chú thích

Tham khảo phong cách biên dịch tĩnh của [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), việc tạo mã front-end được thực hiện hoàn toàn bằng Rust, không cần phụ thuộc runtime Node hoặc Bun của host:

- Struct và tuple tiếp tục sử dụng biểu diễn mảng vị trí nén; các combinator gốc được tái sử dụng sẽ được trích xuất tại thời điểm biên dịch vào các tệp chia sẻ _e.js và _d.js. Các kiểu có chữ ký giống nhau được tự động tái xuất khẩu để tái sử dụng, kết hợp với bộ đóng gói để loại bỏ cây mã không cần thiết theo yêu cầu.
- Tạo đồng thời một đối tượng hằng số chỉ số trường cho struct, vừa hỗ trợ giải cấu trúc mảng, vừa hỗ trợ truy cập trường theo tên thông qua hằng số chỉ số mà không tốn chi phí bao bọc đối tượng.
- Enum không có payload tạo thành đối tượng hằng số nguyên có tên; enum có payload tạo thành union tuple có thể phân biệt; enum và struct lỗi nghiệp vụ tự động được liên kết với bộ giải mã lỗi tương ứng của lời gọi.
- Mỗi tệp giao diện nhập các nguyên ngữ gọi cơ bản từ ./_.js, tự động liên kết số thứ tự hàm, bộ mã hóa tham số đầu vào, bộ giải mã tham số đầu ra và bộ giải mã lỗi.
- Tạo đồng thời các tệp khai báo .d.ts hoàn chỉnh, tận dụng tuple có tên của TypeScript để giữ lại tất cả tên trường, kiểu hằng số chỉ số trường và định nghĩa biến thể enum.
- Trích xuất các chú thích tài liệu từ mã nguồn Rust và tự động truyền xuyên sang các hàm, tham số, struct, trường và biến thể enum trong tệp .js và .d.ts được tạo.

## Nhân học phía front-end

### Cấu hình runtime

Runtime phía front-end ./_.js xuất khẩu State, StatusError và các hook cấu hình môi trường sau:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Thiết lập địa chỉ cơ sở của giao diện hoặc tiền tố route
setBase('/api')

// Tùy chọn: điều chỉnh giới hạn gộp lô (mặc định mỗi lô tối đa 64 mục, 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Đăng ký logic hộp thoại mã xác minh bất đồng bộ, mỗi lần kích hoạt gọi riêng biệt, không hợp nhất với nhau
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Đăng ký hook mã trạng thái toàn cục, giá trị trả về có thể dùng để hủy đăng ký
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Gọi nghiệp vụ và gộp lô tự động

Các hàm front-end được tạo hoạt động tương tự các hàm bất đồng bộ thông thường; runtime duy trì hàng đợi chờ gửi theo route, và hỗ trợ truyền signal và headers thông qua tham số tùy chọn cuối cùng:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Các lời gọi gửi đến cùng một route trong cùng một vòng lặp sự kiện sẽ tự động được gộp thành một yêu cầu PUT duy nhất qua microtask
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Có thể truy cập trường thông qua giải cấu trúc hoặc hằng số chỉ số struct, không có đối tượng bao bọc bổ sung
const [uid, name] = user
console.log(uid, name, user[User.name])

// Lỗi nghiệp vụ kiểu mạnh được tự động giải mã rồi ném ra
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Mật khẩu sai')
  }
}

// Đẩy luồng từ phía server trả về AsyncIterable, hỗ trợ AbortSignal để ngắt chủ động
const ac = new AbortController()
for await (const chunk of complete('Xin chào', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Quy tắc gộp lô và gửi trực tiếp:

- Các lời gọi đơn lẻ đến cùng một route được đưa vào hàng đợi và một microtask sẽ được điều phối để xả hàng đợi ngay khi mục đầu tiên được thêm vào; khi số mục trong hàng đợi hoặc số byte đã mã hóa đạt giới hạn thì gửi ngay lập tức.
- Các lời gọi thử lại mang header xác minh c, các payload siêu lớn vượt ngưỡng byte của một lô, và các lời gọi luồng từ server sẽ tự động bỏ qua hàng đợi gộp lô và khởi tạo yêu cầu PUT độc lập, nhằm tránh ngắt nhầm các lời gọi ngắn trong cùng lô khi phía front-end hủy yêu cầu luồng.

## Bộ nhớ đệm chứng chỉ động

Đối với các kịch bản TLS và QUIC đa tên miền, cung cấp hợp đồng tải chứng chỉ và bộ nhớ đệm không khóa trên một lõi:

- Tách rời thích ứng lưu trữ: hio_cert_trait::CertLoader không yêu cầu ràng buộc Send, lớp dưới có thể trực tiếp giữ pool kết nối cục bộ thread; load nhận SNI tùy chọn (nếu không có SNI có thể trả về CertScope::Default), và hỗ trợ phạm vi Exact cũng như Wildcard.
- Hợp nhất và loại bỏ song song: hio_cert::CertStore được chia sẻ qua Rc trên một lõi; các yêu cầu tải lạnh cùng tên miền đến đồng thời được hợp nhất thành một lần truy cập nguồn duy nhất và được kiểm soát bằng thời gian chờ; hỗ trợ chính sách loại bỏ S3-FIFO và LRU, bộ nhớ đệm âm cho kết quả rỗng và lỗi, cũng như dọn dẹp định kỳ ở chế độ nền.
- Xóa an toàn khi hết hạn: khi phát hiện chứng chỉ hết hạn, truyền ExpiredCert chứa dấu vân tay SHA-256 của chứng chỉ lá đến CertLoader::remove, nhằm tránh xóa nhầm chứng chỉ mới trong các kịch bản gia hạn song song.
- Tái sử dụng đa giao thức: cùng một CertStore sử dụng resolve_tcp và resolve_quic để lần lượt tạo và lưu bộ nhớ đệm cấu hình server TCP và QUIC theo danh sách ALPN đã cấu hình, đồng thời triển khai giao diện SniResolve để kết nối trực tiếp với quá trình bắt tay TLS.

## Đóng hệ thống thanh lịch và khởi động lại không gián đoạn

### Tín hiệu dừng và làm rỗng kết nối

Phía máy chủ lắng nghe tín hiệu ngắt và kết thúc qua hio_signal::ShutdownFlag (Server::with_shutdown_flag hoặc facade Server::with_ctrl_c):

- Khi nhận được tín hiệu, ngay lập tức ngừng tiếp nhận kết nối mới, đánh thức và đóng các kết nối dài đang nhàn rỗi; đồng thời gửi khung GOAWAY đến các kết nối HTTP/2 và HTTP/3 đang hoạt động để thông báo máy khách di chuyển.
- Đợi các yêu cầu đang xử lý và luồng hoạt động hoàn tất tự nhiên trong cửa sổ drain_timeout; sau khi vượt thời gian, thu hồi có trật tự các kết nối còn lại và thoát tiến trình.

### Khởi động lại nóng trên Linux phối hợp với systemd

Dành cho kiến trúc vòng lặp sự kiện độc lập theo từng nhân trên Linux, hio_restart và hio_quic_dcid phối hợp thực hiện khởi động lại nóng không mất gói tin:

- Phân luồng nhân và di chuyển TCP: Mỗi nhân làm việc lắng nghe cổng qua SO_REUSEPORT; trên Linux, KernelRouter tạo bảng ánh xạ chia sẻ và gắn BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); sau khi phiên bản mới sẵn sàng, chuyển đổi thế hệ active_gen để kết nối mới đi vào tiến trình mới, kết hợp với net.ipv4.tcp_migrate_req để di chuyển các kết nối bắt tay chưa được accept lấy ra.
- Định tuyến QUIC dựa trên DCID: Phía máy chủ QUIC mã hóa phiên bản magic, số hiệu thế hệ và số nhân làm việc vào định danh kết nối đích DcidRoute; trong cửa sổ nâng cấp, chương trình eBPF chuyển các gói bắt tay đầu dài đến thế hệ mới, còn các gói dữ liệu đầu ngắn mang thế hệ cũ được chuyển về nhân tương ứng của tiến trình cũ; tiến trình cũ phối hợp gửi HTTP/3 GOAWAY để hướng dẫn máy khách di chuyển.
- Quy trình phối hợp systemd: Đơn vị dịch vụ sử dụng chế độ Type=notify, SdNotify báo cáo các trạng thái Ready, Reloading và Stopping cho systemd, và chuyển giao bộ mô tả tệp bảng ánh xạ BPF qua socket miền Unix trước khi thông báo phiên bản cũ dọn dẹp.
- Phương án dự phòng cho máy phát triển và môi trường bị hạn chế: Trên macOS hoặc trong môi trường thiếu quyền CAP_BPF / CAP_NET_ADMIN, hệ thống tự động hạ cấp xuống việc chuyển giao bộ mô tả tệp lắng nghe qua SCM_RIGHTS (handoff_listener) của socket miền Unix, kết hợp GOAWAY để hoàn tất dọn dẹp kết nối.
