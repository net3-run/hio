# hio_api

Marco unificado de HTTP (HTTP/1.1, HTTP/2 e HTTP/3), caché dinámica de certificados e procesamento por lotes en fluxo, baseado no tempo de execución asíncrono local por fío hio e na codificación/decodificación binaria columnar de [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Todas as solicitudes RPC empregarán PUT; as entradas, saídas e erros de negocio codifícanse con icode. Cada solicitude admite chamadas concurrentes multiplexadas e envíos en fluxo desde o servidor, xerando automaticamente enumeracións incrementais e módulos de chamada para o navegador mediante escaneo baseado en convencións puras e sen macros.

## Obxectivos do deseño

- Servidor unificado multiprotocolo: por defecto ofrece HTTP/1.1 e permite activar baixo demanda TLS, HTTP/2 e as súas propias implementacións de QUIC e HTTP/3, expoñendo unha abstracción uniforme de enrutamento e respostas en fluxo.
- Arquitectura local por fío sen bloqueos: mantén o modelo de hio, no que cada núcleo dispón dun bucle de eventos exclusivo; a ruta crítica non introduce bloqueos entre núcleos, operacións atómicas nin asignación dinámica, e a cadea de complementos monómorfasea na fase de compilación.
- Procesamento por lotes agrupados e fluxos multiplexados: permite asociar complementos independentes a cada ruta. As chamadas concurrentes da mesma ruta empaquetanse nunha única solicitude PUT; o servidor execútalas concurrentemente e reenvía as respostas en fluxo segundo a orde de finalización mediante enquadramento explícito. Tamén admite envíos continuos desde o servidor para unha soa chamada.
- Mecanismo de barreira para cabeceiros de escrita: o xerador de código examina na fase de compilación se as sinaturas das interfaces inclúen SetCookie ou SetHeader e xera RpcHandler::writes_head. O servidor adiata a emisión dos cabeceiros de resposta ata que rematen todas as chamadas de escrita de cabeceiros; cando todo está listo, emite os cabeceiros xuntos e retoma a saída en fluxo.
- Caché dinámica de certificados sen bloqueos nun único núcleo: carga e combina baixo demanda as solicitudes concurrentes segundo o SNI, admite o uso compartido de certificados comodín e callbacks de caducidade, e fai que a mesma instancia de caché emita configuracións de servidor TCP e QUIC segundo o ALPN.
- Xeración de código baseada en convencións puras e sen macros: analiza mediante a sintaxe de Rust os directorios designados e as funcións asíncronas públicas, mantén de forma incremental enumeracións de funcións con identificadores nunca reutilizados e distribuidores, e xera módulos JS con tree-shaking baixo demanda e declaracións completas de tipos en correspondencia con [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Agrupación automática transparente e reintento con captcha: o tempo de execución do navegador executa microtarefas por ruta para agrupar solicitudes automaticamente; as chamadas en fluxo do servidor envíanse de forma independente e admiten cancelación. Cando se recibe un código de estado de captcha, non se agrupan as xanelas emerxentes: cada chamada reinténtase por separado e as credenciais retransmítense mediante cabeceiros.
- Reinicio sen interrupcións e apagado elegante: integra ShutdownFlag para esgotar as operacións pendentes durante a parada. Para Linux, ofrece un proceso de reinicio en quente sen perdas de paquetes compatible con systemd, que abrangue a migración TCP e o enrutamento do kernel de QUIC baseado na codificación DCID.

## División de módulos

O directorio api só conserva o conxunto RPC de alto nivel:

- api/core (hio_api_core): núcleo de procesamento por lotes en fluxo baseado en icode; define a fragmentación explícita das respostas, os códigos de estado State, o contexto de solicitude Ctx e a lectura de atributos, a caché de extractores dentro do mesmo lote, a barreira de cabeceiros de escrita RpcHandler::writes_head e StreamTx.
- api/cookie (hio_api_cookie): complemento para cookies de dispositivo e extractor de DeviceId; cada cookie i transporta un identificador de lonxitude fixa e a data de emisión.
- api/captcha (hio_api_captcha): extractor de credenciais para reintentos de captcha que decodifica o base64url sen recheo incluído no cabeceiro c.
- api/gen (hio_api_gen / hio-api-gen): ferramenta de liña de comandos para escaneo da sintaxe de Rust e xeración de código. Analiza os parámetros mediante clap_args e produce enumeracións Func incrementais e estables, distribuidores para o servidor, módulos de codificación/decodificación para o frontend e declaracións de tipos.
- api/js: tempo de execución para o navegador, _.js, que ofrece unha cola de microtarefas para agrupación automática, análise de fragmentos en fluxo, reintentos independentes de captcha e ganchos para códigos de estado.

## Ergonomía do backend

### Definición de interfaces baseada en convencións puras e sen macros

Seguindo a convención de directorios de [hpc](https://github.com/i18n-site/hpc), os submódulos públicos situados no directorio raíz escánianse e convértense en grupos de rutas; as funcións asíncronas públicas de cada submódulo expoñense directamente como interfaces, sen necesidade de engadir macros de proceso ás funcións de negocio.

Por exemplo, a correspondencia de directorios é a seguinte:

- pub mod pub_api dentro de api/mod.rs expóñese como o módulo de rutas gen::pub_api
- pub async fn signin dentro de api/auth.rs expóñese como unha interface dese grupo

Os parámetros distínguense automaticamente segundo o seu tipo durante a análise sintáctica:

- As primitivas e manillares do marco, incluídos &Ctx, SetCookie, SetHeader e StreamTx, non se inclúen na lista de parámetros do frontend.
- Todos os extractores decláranse mediante Ext, por exemplo Ext(user): Ext<AuthUser>; os tipos de negocio escríbense coa súa ruta completa, como Ext<hio_srv_mw::Ip> ou Ext<hio_api_cookie::DeviceId>, e o contexto do servidor extráelos automaticamente.
- Todos os demais parámetros mapeanse, segundo a orde de declaración, aos argumentos de entrada das chamadas do frontend; o conxunto transmítese codificado con icode.

Exemplo de función de negocio:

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

// Chamada unaria: omítase o segundo parámetro xenérico cando non sexa necesario definir un tipo de erro personalizado
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Extractor personalizado e erro de negocio fortemente tipado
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

// Interface que escribe cabeceiros de resposta: se a sinatura inclúe SetCookie ou SetHeader, marca writes_head como true no código xerado
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Devolve un código de estado de captcha cunha carga útil opcional challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Os erros de negocio convértense automaticamente en fotogramas de erro fortemente tipados mediante ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Envío en fluxo desde o servidor: envía entradas de forma continua mediante StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Se o cliente se desconecta, send devolve un erro; a función sae inmediatamente e libera a tarefa ascendente
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractores e caché dentro do mesmo lote

Todas as chamadas concurrentes dun mesmo lote comparten o contexto de solicitude Ctx. Unha vez que un extractor personalizado implementa Extract, almacénase en caché segundo TypeId no contexto local por fío durante ese lote, evitando que múltiples subchamadas concurrentes consulten repetidamente o estado de sesión ou a base de datos.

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
      // Interrompe directamente a subchamada actual mediante un código de estado do marco
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barreira de cabeceiros de escrita e execución concurrente

Os cabeceiros de resposta HTTP deben enviarse antes do primeiro fragmento do corpo; en caso contrario, o servidor xa non poderá emitir Set-Cookie.

O xerador de código crea RpcHandler::writes_head(&self, func_id: u32) -> bool segundo a sinatura da función de negocio. O servidor cambia o modo de saída en función de se o lote inclúe chamadas de escrita de cabeceiros:

- Cando un lote normal non inclúe interfaces que escriban cabeceiros, o complemento externo emite inmediatamente os cabeceiros de resposta HTTP tras escribilos, e as subchamadas execútanse concurrentemente e reenvían os fotogramas segundo a orde de finalización.
- Cando un lote inclúe interfaces de cabeceira de escritura, todas as subchamadas seguen iniciándose simultaneamente de forma concurrente, pero a emisión dos cabeceiros da resposta HTTP aprózase ata que rematen todas as interfaces de cabeceira de escritura; as tramas de chamadas normais que rematen antes almacénanse temporalmente nun búfer de memoria e, cando a última interface de cabeceira de escritura remate ou saia prematuramente, combínanse os cabeceiros de resposta e emítense de inmediato; despois, bárrase o búfer e reanímase a saída en fluxo directo.

### Enrutamento, middleware e inicio

O enrutamento emprégase mediante unha montaxe xenérica encadeada e permite a convivencia de enrutamento HTTP normal e enrutamento por lotes agrupados; todos os enrutamentos e middleware combínanse como instancias únicas durante a compilación, sen sobrecarga de distribución dinámica. As capas envólvense de dentro cara fóra segundo a orde de rexistro; as capas rexistradas posteriormente sitúanse no exterior e reciben primeiro as solicitudes.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grupo público: monta o middleware de cookie de identificación do dispositivo
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grupo de autenticación: permite montar middleware independente segundo sexa necesario antes de incorporalo ao enrutamento principal
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Enrutamento HTTP normal
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware externo común
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // O acceso con credenciais entre dominios para a cookie do dispositivo debe activarse explicitamente
        .with_credential(true)
        // O cabeceiro de reintento do código de verificación debe permitirse explicitamente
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

O subsistema hio_srv::Server ofrece puntos de entrada explícitos para o controlador: Server::on(core, addr) e Server::with_listener(listener); ao activar a funcionalidade h3, pódense servir simultaneamente HTTP/1.1, HTTP/2 e HTTP/3 no mesmo porto mediante with_alt_svc e serve_h3(app, h3_cfg), compartindo o mesmo conxunto de enrutamentos, middleware e indicador de apagado.

### Middleware e ferramentas de solicitude

Tomando como referencia [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) e [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), extráense un middleware e un extractor locais para cada fío. A cookie do dispositivo é proporcionada por `hio_api_cookie`, o middleware HTTP xeral por `hio_srv_mw` e as credenciais do código de verificación por `hio_api_captcha`:

- CookieI: emprégase unicamente unha cookie i, cun valor formado por dezaseis bytes de identificación do dispositivo máis catro caracteres de duración fixa que indican a data de emisión; se falta ou é inválida, xéranse bytes aleatorios, codifícanse en base64url e emítese a cookie cos atributos HttpOnly, Secure, Path=/ e Partitioned, cun período de valideza máximo de catrocentos días.
- Renovación automática: se a data de emisión supera o intervalo predeterminado de renovación, duns doce días, ou se sitúa no futuro, reemítese a mesma cookie i e actualízase a data de emisión; as solicitudes dentro do intervalo non escriben cabeceiros de resposta. O proxy de bordo toma os primeiros 22 caracteres como clave estable para o enrutamento.
- Estratexia de dominio: por defecto, emprégase CookieDomain::AUTO_TLD para extraer a etiqueta do dominio principal final a partir do Host da solicitude (o número de etiquetas pode axustarse mediante with_tld_level); tamén se admiten CookieDomain::fixed para especificar un dominio fixo e CookieDomain::HOST_ONLY para que actúe unicamente sobre o Host actual.
- RealIp: por defecto, non se confía nos cabeceiros de solicitude dos proxies; tras chamar a .trusted(), resólvese a dirección real do cliente segundo a orde de prioridade CF-Connecting-IP, X-Real-IP e X-Forwarded-For; se non coincide ningunha ou a confianza non está activada, recórrese á dirección do extremo remoto da conexión.
- CaptchaToken: le a credencial do código de verificación codificada en base64url do cabeceiro de solicitu de reintento c e insírea no contexto para que a interface a verifique.
- Cors: admite CorsOrigin::Any, CorsOrigin::Echo e CorsOrigin::Fixed, e intercepta automaticamente as solicitudes previas OPTIONS para devolver 204; por defecto, só permite content-type, e o cabeceiro do código de verificación engádese mediante allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: comprueba durante a fase de middleware que a lonxitude do corpo da solicitude en bytes non supere o límite; se o supera, devolve 413 Payload Too Large.
- TraceLog: cando está activado o obxectivo de rexistro Info correspondente, rexistra o método, a ruta, o código de estado, a dirección do extremo remoto e o tempo transcorrido en microsegundos de cada solicitude.

## Protocolo de liña e códigos de estado

### Fragmentación de solicitudes e respostas

O método da solicitude é sempre PUT e o corpo da solicitude contén un único CallLi codificado en icode:

- id_li: lista de números de secuencia das chamadas; dentro do mesmo lote, ningún número se repite
- func_li: lista de números de enumeración das funcións
- arg_li: lista de bytes codificados en icode correspondentes aos parámetros de entrada

A resposta devolve HTTP 200 e, dentro do fluxo DATA de HTTP/1.1 Transfer-Encoding: chunked ou de HTTP/2 e HTTP/3, emprégase unha fragmentación con lonxitude explícita, cuxa análise é independente das fronteiras de fragmentación da capa de transporte:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Dentro do mesmo lote, os distintos call_id devólvense segundo a orde real de finalización; as interfaces de fluxo do servidor emiten varias tramas StreamItem consecutivas para o mesmo call_id e, ao final, envían StreamEnd ou unha trama de erro. Cando call_id é 0, indica un erro de nivel de lote, como un fallo na descodificación de todo o lote ou un exceso no número de chamadas ou no tamaño.

### Definición dos códigos de estado

O subsistema emprega u8 para representar o estado dunha única chamada; o marco reserva os seguintes significados:

- Ok: a chamada unaria completouse correctamente; a carga útil contén os bytes do valor de retorno codificados en icode
- StreamItem: envía un único elemento de datos mediante fluxo; a carga útil contén os bytes do tipo de elemento codificados en icode
- StreamEnd: finalización normal do envío mediante fluxo; a carga útil está baleira
- Err: a capa de aplicación devolve un erro; a carga útil contén os bytes do tipo de erro da interface codificados en icode
- Captcha: requírese verificación humana; a carga útil contén datos opcionais do desafío do código de verificación
- NeedSignin: non se iniciou sesión ou a sesión expirou
- NoPermission: permisos insuficientes
- RateLimit: activouse a limitación de taxa
- MissFunc: o número da función non existe ou foi retirado
- ArgsInvalid: fallou a descodificación do corpo da solicitude, dos parámetros de entrada ou do cabeceiro do código de verificación
- BatchLimit: o número de chamadas dun lote ou o tamaño da carga útil superou o límite
- Internal: erro interno non previsto no servidor
- MiddlewareErr: o middleware rexeitou a solicitude ou fallou na súa execución

### Mecanismo de reintento do código de verificación

Cando varias subchamadas concurrentes activan simultaneamente Captcha, o frontend non fusiona as xanelas emerxentes do código de verificación, senón que activa de forma independente, para cada call_id, a función asíncrona de código de verificación rexistrada polo usuario; tras obter a credencial, reenvía por separado unha solicitude PUT e transmite a credencial codificada en base64url ao servidor mediante o cabeceiro HTTP c.

## Xeración de código e evolución incremental

### Escaneo e parámetros de comando

A ferramenta de liña de comandos analiza os parámetros mediante clap_args e escanea os módulos e funcións públicos do directorio de código fonte especificado:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parámetro posicional: ruta do directorio de código fonte da API de Rust (que inclúa mod.rs ou lib.rs)
- --rs: directorio de saída para os enumeradores, vinculadores de enrutamento e distribuidores de Rust xerados
- --js：directorio de saída para a codificación/decodificación do frontend, as funcións de interface e as declaracións de tipos xeradas
- --runtime：ruta para importar o tempo de execución do frontend no código xerado; por defecto, ./_.js
- --icode-pkg：nome do paquete base de tempo de execución de icode que se importa no código xerado; por defecto, @i18n.site/icode
- --bigint-type：asocia o alias de tipo especificado á codificación/decodificación de BigInt (u64n ou i64n); permítese separar por comas ou pasar repetidamente

### Xeración estable e incremental de enumeracións e estruturas de parámetros de entrada

Cada escaneo le primeiro os ficheiros xerados existentes e alinea os números co nome completo da función; as funcións novas reciben números consecutivos, mentres que as eliminadas conservan o seu número mediante comentarios para ocupar o espazo e nunca se reutiliza. Se no futuro se recupera unha función co mesmo nome, continúa usando o número orixinal, garantindo así a compatibilidade entre versións durante as publicacións graduais e os reinicios en quente:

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

Para os parámetros de entrada das funcións de negocio, agás os do marco, aplícanse automaticamente as seguintes regras:

- Cando non hai parámetros de negocio, envíase directamente unha carga útil baleira, sen xerar ningunha estrutura adicional.
- Cando o único parámetro de negocio xa é unha estrutura personalizada, reutilízase directamente esa estrutura.
- Un único parámetro escalar, de contedor ou de enumeración, así como as funcións con varios parámetros, fan que se sintetice automaticamente no ficheiro xerado unha estrutura oculta de parámetros de entrada, capaz de transportar as notas metadatos de icode, permitindo engadir posteriormente parámetros opcionais ao final sen romper a compatibilidade cos clientes antigos.
- Se unha función de negocio recibe parámetros como &str ou &[u8], a estrutura de parámetros de entrada xerada inclúe automaticamente parámetros de vida útil e decódese mediante empréstitos sen copia desde o búfer da solicitude; os parámetros Option consecutivos ao final reciben automaticamente a marca de valor predeterminado de icode.

### Seguimento e verificación da alcanzabilidade dos tipos

O escáner parte dos tipos raíz das interfaces expostas por cada ruta e segue cara abaixo as referencias a estruturas personalizadas, enumeracións e alias de tipos en varios módulos e espazos de traballo, a través dos parámetros de entrada, dos valores de retorno, das entradas de StreamTx e dos erros de negocio:

- Só se xeran os tipos realmente alcanzables pola interface; as estruturas de datos internas privadas non se expoñen ao frontend.
- As estruturas xenéricas despregánse mediante monadización cos argumentos concretos da interface; os alias de tipo type resólvense automaticamente.
- Sincronízanse os atributos skip e default constante nos campos; se o valor predeterminado contén expresións complexas que non se poden avaliar en tempo de compilación estático, emítese un erro durante o escaneo.
- Para os tipos enteiros que requiren precisión completa de sesenta e catro bits, permítese usar --bigint-type para asociar alias específicos á codificación/decodificación de BigInt, evitando a perda de precisión dos flotantes de dobre precisión dos navegadores.
- Se algún tipo personalizado alcanzable carece das derivacións Encode ou Decode de icode, o escaneo localiza directamente a ruta do ficheiro e emite un erro.

### Estrutura dos produtos JS e transmisión transparente de comentarios

Seguindo o estilo de compilación estática de [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), a xeración do código frontend faise integramente en Rust, sen depender do tempo de execución de Node ou Bun do sistema anfitrión:

- As estruturas e as tuplas continúan representándose mediante arrays compactos por posición; durante a compilación, os combinadores nativos reutilizados extráense a ficheiros compartidos _e.js e _d.js, e os tipos coa mesma sinatura reexportanse automaticamente para a súa reutilización, coa árbore de código podada segundo as necesidades polo empaquetador.
- Para cada estrutura xérase tamén un obxecto constante con índices dos campos, que permite tanto a desestruturación por array como acceder aos campos polo seu nome mediante constantes de índice, sen engadir custos de envoltura de obxectos.
- As enumeracións sen carga útil xeran obxectos constantes con nomes para os seus valores enteiros; as enumeracións con carga útil xeran unións de tuplas discriminables; e as enumeracións e estruturas de erros de negocio vincúlanse automaticamente ao decodificador de erros correspondente da chamada.
- Cada ficheiro de interface importa desde ./_.js as primitivas básicas de chamada e asocia automaticamente o número da función, o codificador de parámetros de entrada, o decodificador de parámetros de saída e o decodificador de erros.
- Xéranse tamén ficheiros de declaración .d.ts completos, empregando tuplas nomeadas de TypeScript para conservar todos os nomes dos campos, os tipos das constantes de índice dos campos e as definicións das variantes das enumeracións.
- Extraense os comentarios de documentación do código fonte de Rust e transmítense automaticamente ás funcións, parámetros, estruturas, campos e variantes de enumeración xerados nos ficheiros .js e .d.ts.

## Ergonomía do frontend

### Configuración do tempo de execución

O tempo de execución do frontend ./_.js exporta State, StatusError e os seguintes ganchos de configuración do entorno:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Establece a dirección base da interface ou o prefixo da ruta
setBase('/api')

// Opcional: axusta o límite de agrupación (por defecto, ata sesenta e catro solicitudes e douscentos cincuenta e seis KiB por lote)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Rexistra a lóxica da xanela emerxente de verificación asíncrona; cada activación invócase por separado, sen fusionarse
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Rexistra un gancho global para códigos de estado; o valor de retorno pode usarse para cancelar a subscrición
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Chamadas de negocio e agrupación automática

As funcións frontend xeradas son iguais ca as funcións asíncronas habituais. O tempo de execución mantén unha cola de envío por ruta e permite pasar signal e headers mediante o último parámetro opcional:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// As chamadas enviadas á mesma ruta dentro do mesmo bucle de eventos fusionánse automaticamente nunha única PUT mediante microtarefas
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// É posible acceder aos campos mediante desestruturación ou constantes de índice da estrutura, sen obxectos de envoltura adicionais
const [uid, name] = user
console.log(uid, name, user[User.name])

// Os erros de negocio fortemente tipados decódense automaticamente e lánzanse
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Contraseña incorrecta')
  }
}

// A transmisión en fluxo do servidor devolve un AsyncIterable e permite interromper activamente mediante AbortSignal
const ac = new AbortController()
for await (const chunk of complete('你好', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Regras de agrupación e envío directo:

- As chamadas unarias da mesma ruta engádense á cola e, cando se incorpora a primeira entrada, prográmase unha microtarefa para vaciala de maneira unificada; cando o número de entradas da cola ou o tamaño en bytes codificados alcanza o límite, envíase inmediatamente antes de tempo.
- As chamadas de reintento que inclúen o cabezal de verificación c, as cargas útiles excesivamente grandes que superan o límite de bytes dun lote e as chamadas en fluxo do servidor evitan automaticamente a cola de agrupación e inician solicitudes PUT independentes, para evitar que a cancelación dunha solicitude en fluxo no frontend interrompa por erro as chamadas curtas do mesmo lote.

## Almacenamento en caché dinámico de certificados

Para escenarios con TLS e QUIC en varios dominios, ofrécese un contrato de carga de certificados e unha caché sen bloqueos dun único núcleo:

- Adaptación do almacenamento desacoplada: hio_cert_trait::CertLoader non require a restrición Send e pode manter directamente no nivel inferior un conxunto de conexións por hilo; load recibe un SNI opcional (cando non hai SNI pode devolver CertScope::Default) e admite ámbitos Exact e Wildcard.
- Fusión concurrente e eliminación: hio_cert::CertStore compártese mediante Rc nun único núcleo; as cargas en frío concurrentes para o mesmo dominio fusionánse nunha única recuperación desde a fonte e están controladas por un límite de tempo. Admite estratexias de eliminación S3-FIFO e LRU, caché negativa de resultados baleiros e erros, así como limpeza programada en segundo plano.
- Eliminación segura ao expirar: cando se detecta que un certificado expirou, pásase a CertLoader::remove un ExpiredCert que inclúe a pegada SHA-256 do certificado folla, evitando así eliminar por erro un certificado novo en escenarios de renovación concurrente.
- Reutilización entre protocolos: o mesmo CertStore xera e almacena en caché as configuracións de servidor TCP e QUIC mediante resolve_tcp e resolve_quic, respectivamente, segundo as listas ALPN configuradas, e implementa a interface SniResolve para conectarse directamente ao apretón de mans TLS.

## Peche elegante e reinicio sen interrupcións

### Sinal de apagado e baleirado das conexións

O servidor escucha as sinais de interrupción e terminación mediante hio_signal::ShutdownFlag (Server::with_shutdown_flag ou a fachada Server::with_ctrl_c):

- Ao recibir unha sinalización, deixa de aceptar novas conexións de inmediato, esperta as conexións longas inactivas e péchaas; ao mesmo tempo, envía tramas GOAWAY ás conexións activas de HTTP/2 e HTTP/3 para notificar aos clientes que migren.
- Agarda a que as solicitudes en curso e os fluxos activos rematen de forma natural dentro da xanela de drain_timeout; transcorrido o tempo límite, recóllese ordenadamente as conexións restantes e sáese do proceso.

### Reinicio en quente en Linux con systemd

Diseñado para unha arquitectura de bucle de eventos independente por núcleo en Linux, o reinicio en quente sen perda de paquetes realízase mediante a coordinación de hio_restart e hio_quic_dcid:

- Desvío no kernel e migración TCP: cada núcleo de traballo escoita o porto mediante SO_REUSEPORT; en Linux, KernelRouter crea unha táboa de mapeo compartida e instala BpfProg (BPF_PROG_TYPE_SK_REUSEPORT). Unha vez que a nova instancia está lista, cámbiase a xeración de active_gen para que as novas conexións entren no novo proceso e, en conxunto con net.ipv4.tcp_migrate_req, mígranse as conexións de aperto de mans que aínda non foron extraídas por accept.
- Enrutamento QUIC baseado en DCID: o servidor QUIC codifica o número máxico da versión, o número de xeración e o número do núcleo de traballo no identificador de conexión de destino DcidRoute; durante a xanela de actualización, o programa eBPF entrega os paquetes de aperto de mans de cabeceira longa á nova xeración e reenvía os paquetes de cabeceira curta que levan a xeración antiga ao núcleo correspondente do proceso anterior, que emite HTTP/3 GOAWAY para guiar a migración dos clientes.
- Proceso coordinado con systemd: a unidade de servizo utiliza o modo Type=notify, e SdNotify informa a systemd dos estados Ready, Reloading e Stopping; a través dun socket de dominio Unix transfírense os descritores de ficheiro da táboa de mapeo BPF e, despois, notifica á instancia anterior que drene as conexións.
- Reversión en máquinas de desenvolvemento e contornas restrinxidas: en macOS ou en contornas sen os permisos CAP_BPF / CAP_NET_ADMIN, rebaixase automaticamente a unha modalidade na que se transfiren os descritores de ficheiro de escuta mediante SCM_RIGHTS a través de sockets de dominio Unix (handoff_listener) e, combinado con GOAWAY, completa o baleirado das conexións.
