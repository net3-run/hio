# hio_api

基於 hio 執行緒本機異步執行時與 [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) 列式二進位編解碼的統一 HTTP（HTTP/1.1、HTTP/2、HTTP/3）、動態憑證快取與串流批次處理框架。

RPC 請求統一採用 PUT，輸入、輸出與業務錯誤均使用 icode 編碼，單一請求支援多路並發呼叫與伺服器端串流推送，並透過純約定零宏掃描自動產生增量枚舉與瀏覽器端呼叫模組。

## 設計目標

- 統一多協定伺服器端：預設提供 HTTP/1.1，並根據功能按需啟用 TLS、HTTP/2 與全自研 QUIC、HTTP/3，對外提供一致的路由與串流回應抽象。
- 執行緒本機零鎖架構：沿用 hio 每個核心獨佔的事件迴圈模型，熱路徑不引入跨核心鎖、原子操作與動態分發裝箱，中間件鏈在編譯期單態化。
- 分組批次處理與多路串流：支援在路由上掛載獨立中間件，相同路由的並發呼叫會打包成單一 PUT 傳送，伺服器端並發執行並按完成順序透過顯式分幀串流寫回，同時支援單一呼叫的伺服器端持續推送。
- 寫頭屏障機制：程式碼產生器在編譯期掃描介面簽名是否包含 SetCookie 或 SetHeader，並產生 RpcHandler::writes_head；伺服器端在所有寫頭呼叫結束前暫緩送出回應標頭，待全部就緒後合併標頭並恢復串流輸出。
- 單核無鎖動態憑證快取：根據 SNI 按需載入並合併並發請求，支援萬用字元共用與過期回調，同一個快取實例會分別按 ALPN 輸出 TCP 與 QUIC 伺服器端設定。
- 純約定零宏程式碼產生：使用 Rust 語法解析掃描約定目錄與公開異步函式，增量維護編號永不重用的函式枚舉與分發器，並對標 [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) 產生按需搖樹的 JS 模組與完整類型宣告。
- 無感自動合批與驗證碼重試：瀏覽器執行時按路由執行微任務自動合批，伺服器端串流呼叫獨立傳送且支援取消；觸發驗證碼狀態碼時不合併彈出視窗，逐個呼叫獨立重發，並由請求標頭回傳憑證。
- 零中斷重啟與優雅關機：整合 ShutdownFlag 訊號關機排空，針對 Linux 提供配合 systemd 的零封包遺失熱重啟流程，涵蓋 TCP 遷移與基於 DCID 編碼的 QUIC 核心路由。

## 模組劃分

api 目錄只保留上層 RPC 套件：

- api/core（hio_api_core）：基於 icode 的串流批次處理核心，定義顯式回應分幀、State 狀態碼、Ctx 請求上下文與屬性讀取、同批次提取器快取、RpcHandler::writes_head 寫頭屏障與 StreamTx。
- api/cookie（hio_api_cookie）：裝置 Cookie 中間件與 DeviceId 提取器，單一 i Cookie 攜帶定長識別碼與簽發日期。
- api/captcha（hio_api_captcha）：驗證碼重試憑證提取器，解碼 c 標頭中的無填充 base64url。
- api/gen（hio_api_gen / hio-api-gen）：Rust 語法掃描與程式碼產生命令列工具，基於 clap_args 解析參數，產出增量穩定的 Func 枚舉、伺服器端分發器、前端編解碼模組與類型宣告。
- api/js：瀏覽器端執行時 _.js，提供微任務自動合批佇列、串流分幀解析、驗證碼獨立重試與狀態碼鉤子。

## 後端人體工學

### 純約定零宏介面定義

參考 [hpc](https://github.com/i18n-site/hpc) 的目錄約定，掃描根目錄下的公開子模組即對應路由分組，子模組內的公開異步函式直接對外暴露為介面，無需於業務函式上標註過程宏。

例如目錄映射如下：

- api/mod.rs 中的 pub mod pub_api 暴露為路由模組 gen::pub_api
- api/auth.rs 中的 pub async fn signin 暴露為該分組下的介面

參數按類型在語法解析階段自動區分：

- 框架原語與句柄，包括 &Ctx、SetCookie、SetHeader 與 StreamTx，不進入前端參數清單。
- 提取器統一透過 Ext 宣告，例如 Ext(user): Ext<AuthUser>；業務類型寫完整路徑，如 Ext<hio_srv_mw::Ip>、Ext<hio_api_cookie::DeviceId>，由伺服器端上下文自動提取。
- 其餘全部參數按宣告順序映射為前端呼叫入參，整體以 icode 編碼傳輸。

業務函式寫法範例：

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

// 一元呼叫：無需自訂錯誤類型時省略第二個泛型參數
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// 自訂提取器與強類型業務錯誤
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

// 寫回應標頭介面：簽名包含 SetCookie 或 SetHeader 時，在產生程式碼的 writes_head 中標記為 true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // 傳回驗證碼狀態碼並附帶可選 challenge 負載
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // 業務錯誤透過 ? 自動轉換為強類型錯誤幀
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// 伺服器端串流推送：透過 StreamTx 持續傳送項目
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // 客戶端中斷時 send 傳回錯誤，立即退出並釋放上游任務
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### 提取器與同批次快取

同一批並發呼叫共用請求上下文 Ctx，自訂提取器實作 Extract 後，在同一批次內按 TypeId 快取於執行緒本機上下文中，避免多個並發子呼叫重複查詢登入狀態或資料庫。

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
      // 直接以框架狀態碼中止目前子呼叫
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### 寫頭屏障與並發執行

HTTP 回應標頭必須在第一個回應體分塊之前送出，否則伺服器端無法再下发 Set-Cookie。

程式碼產生器根據業務函式簽名產生 RpcHandler::writes_head(&self, func_id: u32) -> bool，伺服器端按批次內是否包含寫頭呼叫切換輸出模式：

- 一般批次不含寫頭介面時，外層中間件寫完標頭後立即刷出 HTTP 回應標頭，子呼叫並發執行並按完成順序寫回幀。
- 當批次包含寫頭介面時，所有子呼叫仍會同時並發啟動，但在所有寫頭介面全部結束前會暫緩送出 HTTP 回應標頭；先完成的普通呼叫框架會暫存於記憶體緩衝區，當最後一個寫頭介面完成或提前退出時，會合併回應標頭並立即送出，隨後清空緩衝區並恢復直通串流輸出。

### 路由、中間件與啟動

路由採用鏈式泛型組裝，支援普通 HTTP 路由與分組批次處理路由共存；所有路由與中間件均在編譯期單態化組合，無動態分發開銷。層級會按註冊順序由內向外包覆，後註冊的層級位於外層，且最先收到請求。

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // 公開分組：掛載裝置識別 Cookie 中間件
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // 鑑權分組：可視需要掛接獨立中間件，再併入主路由
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // 普通 HTTP 路由
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // 公共外層中間件
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // 裝置 Cookie 跨域需要顯式啟用憑證
        .with_credential(true)
        // 驗證碼重試標頭需要顯式放行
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

底層 hio_srv::Server 提供驅動顯式入口 Server::on(core, addr) 與 Server::with_listener(listener)；啟用 h3 功能時，可透過 with_alt_svc 與 serve_h3(app, h3_cfg) 在同一個端口同時服務 HTTP/1.1、HTTP/2 與 HTTP/3，並共用同一套路由、中間件與關閉標誌。

### 中間件與請求工具

參考 [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) 與 [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip)，提煉為執行緒局部中間件與提取器。裝置 Cookie 由 `hio_api_cookie` 提供，通用 HTTP 中間件由 `hio_srv_mw` 提供，驗證碼憑證由 `hio_api_captcha` 提供：

- CookieI：只使用一個 i Cookie，值為十六位元組裝置識別碼加上固定長度的四字符簽發日；若缺失或無效，則產生隨機位元組並編碼為 base64url 送出，屬性為 HttpOnly、Secure、Path=/、Partitioned，有效期設為上限四百天。
- 自動續期：簽發日超過預設約十二天的續期間隔，或位於未來時，重發同一個 i 並更新簽發日；間隔內的請求不寫回應標頭。邊緣代理取前 22 個字元作為穩定路由金鑰。
- 網域策略：預設使用 CookieDomain::AUTO_TLD 根據請求 Host 提取末尾主域標籤（可透過 with_tld_level 調整標籤數），也支援 CookieDomain::fixed 指定固定網域或 CookieDomain::HOST_ONLY 僅作用於目前 Host。
- RealIp：預設不信任代理請求標頭，呼叫 .trusted() 後依 CF-Connecting-IP、X-Real-IP、X-Forwarded-For 的優先順序解析客戶端真實位址，未命中或未啟用信任時回退到連線對端位址。
- CaptchaToken：讀取重試請求標頭 c 中的 base64url 驗證碼憑證並注入上下文，供介面核验。
- Cors：支援 CorsOrigin::Any、CorsOrigin::Echo 與 CorsOrigin::Fixed，自動攔截 OPTIONS 預檢回傳 204；預設只允許 content-type，驗證碼標頭透過 allow_header(hio_api_captcha::CAPTCHA_HEADER) 追加。
- BodyLimit：在中間件階段校驗請求體位元組長度上限，超出時回傳 413 Payload Too Large。
- TraceLog：在啟用對應 Info 日誌目標時記錄每次請求的方法、路徑、狀態碼、對端位址與微秒耗時。

## 線協定與狀態碼

### 請求與回應分幀

請求方法固定為 PUT，請求體為單一 icode 編碼的 CallLi：

- id_li：呼叫序號列表，同一批次內序號互不重複
- func_li：函數列舉編號列表
- arg_li：對應入參的 icode 編碼位元組列表

回應回傳 HTTP 200，在 HTTP/1.1 Transfer-Encoding: chunked 或 HTTP/2、HTTP/3 的 DATA 流內部使用顯式長度分幀，解析獨立於傳輸層切包邊界：

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

同一批次內不同 call_id 依實際完成順序寫回；伺服器端串流介面會對同一 call_id 連續發出多幀 StreamItem，最後發送 StreamEnd 或錯誤幀。當 call_id 為 0 時，表示整批解碼失敗、數量或體積超限等批次級框架錯誤。

### 狀態碼定義

底層採用 u8 表示單條呼叫狀態，框架保留以下語意：

- Ok：一元呼叫成功，載荷為返回值的 icode 位元組
- StreamItem：串流推送單筆資料，載荷為條目類型的 icode 位元組
- StreamEnd：串流推送正常結束，載荷為空
- Err：業務層回傳錯誤，載荷為介面錯誤類型的 icode 位元組
- Captcha：需要人機驗證，載荷為可選驗證碼挑戰資料
- NeedSignin：未登入或登入狀態失效
- NoPermission：權限不足
- RateLimit：觸發限流
- MissFunc：函數編號不存在或已下線
- ArgsInvalid：請求體、入參或驗證碼請求標頭解碼失敗
- BatchLimit：單批呼叫數量或載荷體積超出上限
- Internal：伺服器端未預期內部錯誤
- MiddlewareErr：中間件拒絕或執行失敗

### 驗證碼重試機制

多個並行子呼叫同時觸發 Captcha 時，前端不合併驗證碼彈窗，而是依每個 call_id 獨立觸發使用者註冊的非同步驗證碼函數，取得憑證後單獨重發一次 PUT 請求，並透過 HTTP 請求標頭 c 攜帶 base64url 憑證直達伺服器端。

## 程式碼產生與增量演進

### 掃描與命令參數

命令列工具基於 clap_args 解析參數，掃描指定原始碼目錄下的公開模組與函數：

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- 位置參數：Rust API 原始碼目錄路徑（包含 mod.rs 或 lib.rs）
- --rs：產生的 Rust 列舉、路由綁定與分發器輸出目錄
- --js：生成的前端編解碼、介面函式與類型宣告輸出目錄
- --runtime：生成程式碼中匯入前端執行時的路徑，預設為 ./_.js
- --icode-pkg：生成程式碼中匯入 icode 基礎執行時套件名稱，預設為 @i18n.site/icode
- --bigint-type：將指定的類型別名映射為 BigInt 編解碼（u64n 或 i64n），支援逗號分隔或重複傳入

### 增量穩定列舉與入參結構生成

每次掃描都會先讀取已有的生成檔案，按函式全名對齊原有編號；新增函式順延分配編號，已刪除的函式以註解保留編號佔位永不重用，若日後恢復同名函式則繼續沿用原編號，確保灰度發布與熱重啟期間前後版本協定相容：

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

對於業務函式除框架參數之外的入參，依以下規則自動處理：

- 零個業務參數時直接傳送空負載，不額外生成結構體。
- 唯一業務參數本身已是自訂結構體時直接重用該結構體。
- 單一標量、容器或列舉入參，以及多參數函式，均自動在生成檔案中合成隱藏的入參結構體，從而攜帶 icode 中繼資料尾註，方便日後在尾部追加可選參數而不破壞舊用戶端相容。
- 業務函式若以 &str 或 &[u8] 接收參數，生成的入參結構體自動攜帶生命週期參數並從請求緩衝零複製借用解碼；尾部連續的 Option 參數自動附加 icode 預設值標記。

### 類型可達性追蹤與校驗

掃描器從各路由暴露的介面根類型出發，沿入參、回傳值、StreamTx 項目與業務錯誤向下追蹤跨模組與工作區引用的自訂結構體、列舉與類型別名：

- 僅生成介面實際可達的類型，內部私有資料結構不會暴露給前端。
- 泛型結構體按介面實參單態化展開；type 別名自動穿透映射。
- 同步欄位上的 skip 與常數 default 屬性；若預設值包含無法在靜態端求值的複雜表示式則在掃描期報錯。
- 針對需要完整六十四位精度的整數類型，支援透過 --bigint-type 將指定別名映射為 BigInt 編解碼，避免瀏覽器雙精度浮點精度遺失。
- 若可達的自訂類型缺少 icode 的 Encode 或 Decode 衍生，掃描階段直接定位檔案路徑並報錯。

### JS 產物結構與註解透傳

參考 [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) 的靜態編譯風格，由純 Rust 實現前端程式碼生成，無需宿主 Node 或 Bun 執行時依賴：

- 結構體與元組沿用緊湊位置陣列表達，在編譯期將重複使用的原生組合子抽取至共享的 _e.js 與 _d.js，同線簽名類型自動重新匯出重用，配合打包器按需搖樹。
- 為結構體同步生成欄位索引常數物件，既支援陣列解構，也支援透過索引常數依名稱存取欄位而保持零物件包裝開銷。
- 無負載列舉生成具名整數常數物件，帶負載列舉生成可辨識元組聯合，業務錯誤列舉與結構體自動綁定到對應呼叫的錯誤解碼器。
- 每個介面檔案從 ./_.js 匯入基礎呼叫原語，自動綁定函式編號、入參編碼器、出參解碼器與錯誤解碼器。
- 同步產出完整 .d.ts 宣告檔案，利用 TypeScript 具名元組保留所有欄位名、欄位索引常數類型與列舉變體定義。
- 提取 Rust 原始碼中的文件註解，自動透傳到生成的 .js 與 .d.ts 中的函式、參數、結構體、欄位與列舉變體上。

## 前端人體工學

### 執行時設定

前端執行時 ./_.js 匯出 State、StatusError 與以下環境設定鉤子：

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// 設定介面基礎位址或路由前綴
setBase('/api')

// 可選：調整合併批次上限（預設單批最多六十四條、二百五十六 KiB）
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// 註冊非同步驗證碼彈窗邏輯，每次觸發單獨呼叫，互不合併
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// 註冊全域狀態碼鉤子，回傳值可用於取消訂閱
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### 業務呼叫與自動合併批次

生成的前端函式與普通非同步函式一致，執行時按路由維護待發佇列，並支援透過末位可選參數傳入 signal 與 headers：

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// 同一事件迴圈內發往同一路由的呼叫透過微任務自動合併為單次 PUT
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// 可透過解構或結構體索引常數存取欄位，無額外包裝物件
const [uid, name] = user
console.log(uid, name, user[User.name])

// 強型別業務錯誤自動解碼後拋出
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('密碼錯誤')
  }
}

// 伺服器端串流推送回傳 AsyncIterable，支援 AbortSignal 主動中斷
const ac = new AbortController()
for await (const chunk of complete('你好', { signal: ac.signal })) {
  processChunk(chunk)
}
```

合併批次與直發規則：

- 同一路由的一元呼叫入佇列並在首個項目加入時調度微任務統一刷出；當佇列項目數或編碼位元組數達至上限時立即提前發送。
- 攜帶驗證碼請求標頭 c 的重試呼叫、超出單批位元組閾值的超大負載以及伺服器端串流呼叫自動繞過合併批次佇列，獨立發起 PUT 請求，避免前端取消串流請求時誤斷同批短呼叫。

## 動態憑證快取

針對多網域 TLS 與 QUIC 情境，提供憑證載入契約與單核無鎖快取：

- 解耦儲存適配：hio_cert_trait::CertLoader 不要求 Send 約束，底層可直接持有執行緒局部連線池；load 接收可選 SNI（無 SNI 時可回傳 CertScope::Default），並支援 Exact 與 Wildcard 範圍。
- 並行合併與淘汰：hio_cert::CertStore 按單核 Rc 共享，並行到來的同網域冷載入合併為一次回源並受逾時控制；支援 S3-FIFO 與 LRU 淘汰策略、空結果與錯誤負快取以及後台定時清理。
- 過期安全刪除：偵測到憑證過期時向 CertLoader::remove 傳入包含葉憑證 SHA-256 指紋的 ExpiredCert，避免並行續簽情境下誤刪新憑證。
- 跨協定重用：同一 CertStore 透過 resolve_tcp 與 resolve_quic 分別按設定好的 ALPN 清單產生並快取 TCP 與 QUIC 伺服器端設定，並實作 SniResolve 介面直接對接 TLS 握手。

## 優雅關閉與零中斷重啟

### 停機訊號與連線排空

伺服器端透過 hio_signal::ShutdownFlag（Server::with_shutdown_flag 或介面 Server::with_ctrl_c）監聽中斷與終止訊號：

- 收到訊號後立即停止接受新連線，喚醒閒置長連線並關閉；同時向活躍 HTTP/2 與 HTTP/3 連線傳送 GOAWAY 幀，通知客戶端遷移。
- 等待進行中的請求與活躍流在 drain_timeout 時間視窗內自然結束，超時後有序回收剩餘連線並結束程序。

### Linux 熱重啟與 systemd 配合

針對 Linux 每核心獨立事件迴圈架構，由 hio_restart 與 hio_quic_dcid 協同實現零封包遺失熱重啟：

- 核心分流與 TCP 遷移：各工作核心透過 SO_REUSEPORT 監聽埠，Linux 下由 KernelRouter 建立共享映射表並掛載 BpfProg（BPF_PROG_TYPE_SK_REUSEPORT）；新實例就緒後切換 active_gen 代次，使新連線進入新程序，並配合 net.ipv4.tcp_migrate_req 遷移尚未被 accept 取出的握手連線。
- 基於 DCID 的 QUIC 路由：QUIC 伺服器端將魔數版本、代次編號與工作核心號編碼至目標連線識別符 DcidRoute 中；升級視窗內，eBPF 程序將長頭握手封包遞送給新代次，並將攜帶舊代次的短頭資料封包遞送回舊程序對應的核心，舊程序則配合發出 HTTP/3 GOAWAY 引導客戶端遷移。
- systemd 協同流程：服務單元採用 Type=notify 模式，由 SdNotify 向 systemd 回報 Ready、Reloading 與 Stopping 狀態，並透過 Unix 領域套接字交接 BPF 映射表檔案描述符後，再通知舊實例排空。
- 開發機與受限環境降級方案：在 macOS 或缺少 CAP_BPF / CAP_NET_ADMIN 權限的環境中，自動降級為透過 Unix 領域套接字 SCM_RIGHTS（handoff_listener）交接監聽檔案描述符，並結合 GOAWAY 完成連線排空。
