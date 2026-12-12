# hio_api

Marco unificado de HTTP (HTTP/1.1, HTTP/2, HTTP/3), caché dinámica de certificados y procesamiento por lotes en flujo, basado en el entorno de ejecución asíncrono local por hilo de hio y en la codificación/decodificación binaria columnar de [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Todas las solicitudes RPC utilizan PUT de forma uniforme; las entradas, salidas y errores de negocio se codifican con icode. Una única solicitud admite llamadas concurrentes multiplexadas y envíos en flujo desde el servidor, y mediante un escaneo puramente basado en convenciones y sin macros se generan automáticamente enumeraciones incrementales y módulos de llamada para el navegador.

## Objetivos del diseño

- Servidor unificado multiprotocolo: por defecto proporciona HTTP/1.1 y, mediante características, activa a demanda TLS, HTTP/2 y QUIC y HTTP/3 totalmente propios, exponiendo una abstracción coherente de rutas y respuestas en flujo.
- Arquitectura local por hilo y sin bloqueos: se mantiene el modelo de hio de bucle de eventos exclusivo por núcleo; en las rutas críticas no se introducen bloqueos entre núcleos, operaciones atómicas ni empaquetado dinámico para despacho, y la cadena de middleware se monomorfiza en tiempo de compilación.
- Procesamiento por lotes agrupado y flujos multiplexados: permite montar middleware independiente en cada ruta. Las llamadas concurrentes a una misma ruta se agrupan y se envían en una única solicitud PUT; el servidor las ejecuta concurrentemente y las devuelve en flujo, en el orden de finalización, mediante tramas explícitas. También admite envíos continuos desde el servidor para una única llamada.
- Mecanismo de barrera para encabezados de escritura: el generador de código escanea en tiempo de compilación si la firma de la interfaz incluye SetCookie o SetHeader y genera RpcHandler::writes_head. El servidor retrasa el envío de los encabezados de respuesta hasta que finalicen todas las llamadas que los escriben; una vez que todas estén listas, envía los encabezados de forma agrupada y reanuda la salida en flujo.
- Caché dinámica de certificados sin bloqueos en un solo núcleo: carga y combina certificados según SNI a demanda de solicitudes concurrentes; admite el uso compartido de comodines y callbacks de expiración. Una misma instancia de caché genera configuraciones de servidor TCP y QUIC diferenciadas según ALPN.
- Generación de código puramente basada en convenciones y sin macros: utiliza el análisis de la sintaxis de Rust para escanear los directorios designados y las funciones asíncronas públicas, mantiene de forma incremental una enumeración de funciones y un distribuidor cuyos identificadores nunca se reutilizan y, en paralelo con [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), genera módulos JS con tree-shaking a demanda y declaraciones de tipos completas.
- Agrupación automática transparente y reintentos con captcha: el entorno de ejecución del navegador ejecuta microtareas por ruta para agrupar automáticamente las solicitudes; las llamadas en flujo del servidor se envían de forma independiente y admiten cancelación. Cuando se devuelve un código de estado de captcha, no se agrupan las ventanas emergentes: cada llamada se reenvía por separado y las credenciales se devuelven mediante encabezados de solicitud.
- Reinicio sin interrupciones y apagado elegante: integra ShutdownFlag para vaciar las colas durante el apagado. Para Linux, proporciona un proceso de reinicio en caliente sin pérdida de paquetes compatible con systemd, que abarca la migración TCP y el enrutamiento del núcleo QUIC basado en la codificación DCID.

## División de módulos

El directorio api solo contiene el conjunto superior de RPC:

- api/core (hio_api_core): núcleo de procesamiento por lotes en flujo basado en icode. Define las tramas explícitas de respuesta, los códigos de estado State, el contexto de solicitud Ctx y la lectura de atributos, la caché de extractores dentro del mismo lote, la barrera de escritura de encabezados RpcHandler::writes_head y StreamTx.
- api/cookie (hio_api_cookie): middleware de cookies de dispositivo y extractor de DeviceId. Cada i Cookie transporta un identificador de longitud fija y la fecha de emisión.
- api/captcha (hio_api_captcha): extractor de credenciales para reintentos de captcha que decodifica el base64url sin relleno contenido en el encabezado c.
- api/gen (hio_api_gen / hio-api-gen): herramienta de línea de comandos para el escaneo de la sintaxis de Rust y la generación de código. Analiza los parámetros mediante clap_args y produce una enumeración Func incremental y estable, un distribuidor para el servidor, módulos de codificación/decodificación para el frontend y declaraciones de tipos.
- api/js: entorno de ejecución para el navegador, en forma de _.js, que proporciona una cola de microtareas para la agrupación automática, un analizador de tramas en flujo, reintentos independientes de captcha y hooks para códigos de estado.

## Ergonomía del backend

### Definición de interfaces puramente basada en convenciones y sin macros

Siguiendo la convención de directorios de [hpc](https://github.com/i18n-site/hpc), los submódulos públicos del directorio raíz se escanean y se corresponden con grupos de rutas. Las funciones asíncronas públicas de cada submódulo se exponen directamente como interfaces, sin necesidad de anotar las funciones de negocio con macros de procedimiento.

Por ejemplo, el mapeo de directorios es el siguiente:

- pub mod pub_api dentro de api/mod.rs se expone como el módulo de rutas gen::pub_api.
- pub async fn signin dentro de api/auth.rs se expone como una interfaz de ese grupo.

Los parámetros se distinguen automáticamente según su tipo durante el análisis sintáctico:

- Las primitivas y manejadores del framework, incluidos &Ctx, SetCookie, SetHeader y StreamTx, no se incluyen en la lista de parámetros del frontend.
- Los extractores se declaran uniformemente mediante Ext, por ejemplo Ext(user): Ext<AuthUser>; los tipos de negocio se escriben con su ruta completa, como Ext<hio_srv_mw::Ip> o Ext<hio_api_cookie::DeviceId>, y se extraen automáticamente del contexto del servidor.
- Todos los demás parámetros se mapean como argumentos de entrada de la llamada al frontend en el orden de su declaración y se transmiten en su totalidad codificados con icode.

Ejemplo de escritura de una función de negocio:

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

// Llamada unaria: se omite el segundo parámetro genérico cuando no se necesita un tipo de error personalizado.
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Extractor personalizado y error de negocio fuertemente tipado.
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

// Interfaz que escribe encabezados de respuesta: si la firma incluye SetCookie o SetHeader, se marca true en writes_head del código generado.
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Devuelve un código de estado de captcha con una carga útil opcional de challenge.
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Los errores de negocio se convierten automáticamente en tramas de error fuertemente tipadas mediante ?.
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Envío en flujo desde el servidor: se envían entradas de forma continua a través de StreamTx.
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Si el cliente cierra la conexión, send devuelve un error; la función sale inmediatamente y libera la tarea ascendente.
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractores y caché dentro del mismo lote

Todas las llamadas concurrentes de un mismo lote comparten el contexto de solicitud Ctx. Una vez que un extractor personalizado implementa Extract, se almacena en caché en el contexto local por hilo según TypeId dentro de ese lote, evitando que múltiples subllamadas concurrentes consulten repetidamente el estado de inicio de sesión o la base de datos.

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
      // Interrumpe directamente la subllamada actual con un código de estado del framework.
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barrera de escritura de encabezados y ejecución concurrente

Los encabezados de respuesta HTTP deben enviarse antes del primer fragmento del cuerpo de respuesta; de lo contrario, el servidor ya no podrá enviar Set-Cookie.

El generador de código crea RpcHandler::writes_head(&self, func_id: u32) -> bool según la firma de la función de negocio. El servidor cambia el modo de salida en función de si el lote incluye llamadas que escriben encabezados:

- Cuando un lote normal no contiene interfaces que escriban encabezados, el middleware externo envía inmediatamente los encabezados HTTP tras terminar de escribirlos, y las subllamadas se ejecutan concurrentemente y devuelven las tramas en el orden de finalización.
- Cuando un lote incluye interfaces de escritura, todas las subllamadas se siguen iniciando simultáneamente, pero el envío de los encabezados de respuesta HTTP se pospone hasta que finalicen todas las interfaces de escritura. Las tramas de llamadas normales que terminan antes se almacenan temporalmente en un búfer de memoria; cuando la última interfaz de escritura finaliza o se retira anticipadamente, se fusionan los encabezados de respuesta y se envían de inmediato, tras lo cual se vacía el búfer y se reanuda la salida en flujo directo.

### Enrutamiento, middleware e inicio

El enrutamiento se construye mediante una cadena genérica y permite coexistir rutas HTTP normales con rutas de procesamiento por lotes agrupadas. Todas las rutas y el middleware se combinan en una única instancia durante la compilación, sin sobrecarga de distribución dinámica. Las capas se anidan de adentro hacia afuera según el orden de registro; las capas registradas posteriormente quedan en el exterior y reciben primero las solicitudes.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grupo público: middleware para montar el identificador de dispositivo en una cookie
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grupo de autenticación: se puede conectar opcionalmente un middleware independiente antes de integrarlo en la ruta principal
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Ruta HTTP normal
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware público de capa externa
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // El acceso cruzado mediante cookies de dispositivo requiere habilitar explícitamente las credenciales
        .with_credential(true)
        // El encabezado de reintentos de captcha debe permitirse explícitamente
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

El subsistema subyacente hio_srv::Server proporciona puntos de entrada explícitos para su ejecución: Server::on(core, addr) y Server::with_listener(listener). Al habilitar la característica h3, se pueden usar with_alt_svc y serve_h3(app, h3_cfg) para servir simultáneamente HTTP/1.1, HTTP/2 y HTTP/3 en el mismo puerto, compartiendo el mismo conjunto de rutas, middleware y bandera de apagado.

### Middleware y herramientas de solicitud

Tomando como referencia [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) y [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), se extraen un middleware y un extractor locales al hilo. La cookie de dispositivo la proporciona `hio_api_cookie`, los middleware HTTP genéricos `hio_srv_mw` y las credenciales de captcha `hio_api_captcha`:

- CookieI: utiliza únicamente una cookie i cuyo valor combina un identificador de dispositivo de dieciséis bytes con una fecha de emisión fija de cuatro caracteres. Si falta o es inválida, se generan bytes aleatorios, se codifican en base64url y se envían; sus atributos son HttpOnly, Secure, Path=/ y Partitioned, con una vigencia máxima de cuatrocientos días.
- Renovación automática: si la fecha de emisión supera el intervalo de renovación predeterminado de aproximadamente doce días o se encuentra en el futuro, se vuelve a enviar la misma cookie i y se actualiza su fecha de emisión. Las solicitudes dentro del intervalo no escriben encabezados de respuesta. El proxy de borde toma los primeros 22 caracteres como clave estable para el enrutamiento.
- Estrategia de dominio: por defecto se usa CookieDomain::AUTO_TLD para extraer la etiqueta de dominio principal del final del Host de la solicitud (el número de etiquetas se puede ajustar con with_tld_level). También se admiten CookieDomain::fixed para especificar un dominio fijo y CookieDomain::HOST_ONLY para que la cookie solo se aplique al Host actual.
- RealIp: por defecto no confía en los encabezados de solicitud de los proxies. Tras llamar a .trusted(), analiza la dirección real del cliente siguiendo el orden de prioridad CF-Connecting-IP, X-Real-IP y X-Forwarded-For. Si no coincide ningún encabezado o la confianza no está habilitada, recurre a la dirección del extremo de la conexión.
- CaptchaToken: lee la credencial de captcha codificada en base64url del encabezado de reintentos c e inyecta su valor en el contexto para que la interfaz pueda verificarlo.
- Cors: admite CorsOrigin::Any, CorsOrigin::Echo y CorsOrigin::Fixed, e intercepta automáticamente las solicitudes de preflight OPTIONS para devolver 204. Por defecto solo permite content-type; el encabezado de captcha se añade mediante allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: comprueba en la fase del middleware que la longitud del cuerpo de la solicitud no supere el límite especificado; de lo contrario, devuelve 413 Payload Too Large.
- TraceLog: cuando está habilitado el objetivo de registro Info correspondiente, registra el método, la ruta, el código de estado, la dirección del extremo y el tiempo transcurrido en microsegundos de cada solicitud.

## Protocolo de línea y códigos de estado

### División en tramas de solicitud y respuesta

El método de solicitud es siempre PUT y el cuerpo contiene un único CallLi codificado en icode:

- id_li: lista de números de secuencia de las llamadas; los números no se repiten dentro del mismo lote
- func_li: lista de números de enumeración de funciones
- arg_li: lista de bytes codificados en icode correspondientes a los parámetros de entrada

La respuesta devuelve HTTP 200 y utiliza tramas con longitud explícita dentro del flujo DATA de HTTP/1.1 con Transfer-Encoding: chunked o de HTTP/2 y HTTP/3. El análisis es independiente de los límites de fragmentación de la capa de transporte:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Dentro del mismo lote, los distintos call_id se devuelven según el orden real de finalización. Las interfaces de flujo del servidor envían varias tramas StreamItem consecutivas para un mismo call_id y, finalmente, envían StreamEnd o una trama de error. Cuando call_id es 0, indica un error a nivel de lote, como fallo en la decodificación de todo el lote o superación del límite de cantidad o tamaño.

### Definición de códigos de estado

El subsistema subyacente utiliza u8 para representar el estado de cada llamada. El marco reserva los siguientes significados:

- Ok: llamada unitaria exitosa; el payload contiene los bytes del valor de retorno codificados en icode
- StreamItem: envío de un único elemento de datos en un flujo; el payload contiene los bytes del tipo de elemento codificados en icode
- StreamEnd: finalización normal del envío en flujo; el payload está vacío
- Err: error devuelto por la capa de aplicación; el payload contiene los bytes del tipo de error de interfaz codificados en icode
- Captcha: se requiere verificación humana; el payload contiene datos opcionales del desafío de captcha
- NeedSignin: no se ha iniciado sesión o el estado de sesión ha caducado
- NoPermission: permisos insuficientes
- RateLimit: se ha activado la limitación de velocidad
- MissFunc: el número de función no existe o ha sido retirado
- ArgsInvalid: fallo al decodificar el cuerpo de la solicitud, los parámetros de entrada o el encabezado de captcha
- BatchLimit: superación del límite de cantidad de llamadas o de tamaño del payload en un único lote
- Internal: error interno no previsto en el servidor
- MiddlewareErr: el middleware ha rechazado la solicitud o su ejecución ha fallado

### Mecanismo de reintentos de captcha

Cuando varias subllamadas concurrentes activan Captcha al mismo tiempo, el frontend no fusiona las ventanas emergentes de captcha. En su lugar, dispara de forma independiente la función asíncrona de captcha registrada por el usuario para cada call_id. Una vez obtenida la credencial, reenvía por separado una solicitud PUT y la transmite directamente al servidor mediante el encabezado HTTP c, que contiene la credencial codificada en base64url.

## Generación de código y evolución incremental

### Escaneo y parámetros de comando

La herramienta de línea de comandos analiza los parámetros mediante clap_args y escanea los módulos y funciones públicos del directorio de código fuente especificado:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parámetro posicional: ruta del directorio de código fuente de la API de Rust que contiene mod.rs o lib.rs
- --rs: directorio de salida para los enums, vinculaciones de rutas y distribuidores generados en Rust
- --js：Directorio de salida para la codificación/descodificación del frontend, las funciones de interfaz y las declaraciones de tipos generadas
- --runtime：Ruta para importar el entorno de ejecución del frontend en el código generado; por defecto es ./_.js
- --icode-pkg：Nombre del paquete de entorno de ejecución básico de icode a importar en el código generado; por defecto es @i18n.site/icode
- --bigint-type：Mapea los alias de tipo especificados a la codificación/descodificación de BigInt (u64n o i64n); se admiten separados por comas o pasados repetidamente

### Generación estable e incremental de enumeraciones y estructuras de parámetros de entrada

Cada vez que se realiza un escaneo, primero se leen los archivos generados existentes y se alinean los números originales según el nombre completo de la función; las funciones nuevas reciben números consecutivos, mientras que las eliminadas conservan su número mediante comentarios como marcadores de posición que nunca se reutilizan. Si más adelante se restaura una función con el mismo nombre, se reanuda el uso del número original, garantizando la compatibilidad de protocolo entre versiones durante el lanzamiento gradual y los reinicios en caliente:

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

Para los parámetros de entrada de las funciones de negocio, excluidos los parámetros del framework, se aplican automáticamente las siguientes reglas:

- Si no hay parámetros de negocio, se envía directamente una carga útil vacía, sin generar estructuras adicionales.
- Si el único parámetro de negocio ya es una estructura personalizada, se reutiliza directamente dicha estructura.
- Los parámetros de entrada escalares, de contenedor o de enumeración individuales, así como las funciones con múltiples parámetros, generan automáticamente en el archivo una estructura de entrada oculta que transporta las anotaciones de metadatos de icode, lo que permite añadir posteriormente parámetros opcionales al final sin romper la compatibilidad con clientes antiguos.
- Si una función de negocio recibe parámetros como &str o &[u8], la estructura de entrada generada incluye automáticamente parámetros de vida útil y los decodifica mediante préstamo sin copia desde el búfer de solicitud; los parámetros Option consecutivos al final reciben automáticamente la marca de valor predeterminado de icode.

### Seguimiento y verificación de la alcanzabilidad de tipos

El escáner parte de los tipos raíz de las interfaces expuestas por cada ruta y sigue hacia abajo las referencias a estructuras personalizadas, enumeraciones y alias de tipo definidos en otros módulos y espacios de trabajo, a través de los parámetros de entrada, los valores de retorno, las entradas de StreamTx y los errores de negocio:

- Solo se generan los tipos realmente alcanzables por la interfaz; las estructuras de datos internas privadas no se exponen al frontend.
- Las estructuras genéricas se expanden y monomorfizan según los argumentos concretos de la interfaz; los alias de tipo se mapean automáticamente de forma transparente.
- Se sincronizan los atributos skip y default constante en los campos; si el valor predeterminado contiene expresiones complejas que no pueden evaluarse en tiempo de compilación, se genera un error durante el escaneo.
- Para los tipos enteros que requieren precisión completa de sesenta y cuatro bits, se puede usar --bigint-type para mapear los alias especificados a la codificación/descodificación de BigInt, evitando así la pérdida de precisión de los flotantes de doble precisión del navegador.
- Si un tipo personalizado alcanzable carece de las derivaciones Encode o Decode de icode, el escaneo localiza directamente la ruta del archivo y genera un error.

### Estructura de los artefactos JS y transmisión transparente de comentarios

Siguiendo el estilo de compilación estática de [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), la generación del código frontend se implementa íntegramente en Rust, sin depender del entorno de ejecución de Node o Bun del host:

- Las estructuras y las tuplas conservan su representación compacta mediante arreglos; en tiempo de compilación, los combinadores nativos reutilizados se extraen en los archivos compartidos _e.js y _d.js, y los tipos con la misma firma se reexportan automáticamente para su reutilización, permitiendo al empaquetador eliminar el código no utilizado según sea necesario.
- Para cada estructura se genera simultáneamente un objeto constante con los índices de los campos, lo que permite tanto la desestructuración por arreglo como el acceso por nombre mediante constantes de índice, sin coste adicional de envoltura de objetos.
- Las enumeraciones sin carga útil generan objetos de constantes enteras con nombre; las enumeraciones con carga útil generan uniones de tuplas discriminables; las enumeraciones y estructuras de errores de negocio se vinculan automáticamente al decodificador de errores correspondiente a la llamada.
- Cada archivo de interfaz importa desde ./_.js las primitivas de llamada básicas y vincula automáticamente el número de función, el codificador de parámetros de entrada, el decodificador de parámetros de salida y el decodificador de errores.
- Se generan simultáneamente archivos de declaración .d.ts completos, utilizando tuplas con nombre de TypeScript para conservar todos los nombres de campo, los tipos de constantes de índice de campo y las definiciones de variantes de enumeración.
- Los comentarios de documentación extraídos del código fuente de Rust se transmiten automáticamente a las funciones, los parámetros, las estructuras, los campos y las variantes de enumeración generados en .js y .d.ts.

## Ergonomía del frontend

### Configuración del entorno de ejecución

El entorno de ejecución del frontend ./_.js exporta State, StatusError y los siguientes ganchos de configuración del entorno:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Establece la dirección base de la interfaz o el prefijo de la ruta
setBase('/api')

// Opcional: ajusta el límite de agrupamiento (por defecto, hasta sesenta y cuatro solicitudes y doscientos cincuenta y seis KiB por lote)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registra la lógica de la ventana emergente de código de verificación asíncrona; se llama por separado cada vez que se activa, sin fusionar llamadas
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registra un gancho global para los códigos de estado; el valor devuelto puede usarse para cancelar la suscripción
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Llamadas de negocio y agrupamiento automático

Las funciones frontend generadas son idénticas a las funciones asíncronas habituales; el entorno de ejecución mantiene una cola de solicitudes pendientes por ruta y permite pasar signal y headers mediante un parámetro opcional final:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Las llamadas dirigidas a la misma ruta dentro del mismo bucle de eventos se fusionan automáticamente en una única PUT mediante microtareas
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Se pueden acceder a los campos mediante desestructuración o constantes de índice de estructura, sin objetos de envoltura adicionales
const [uid, name] = user
console.log(uid, name, user[User.name])

// Los errores de negocio fuertemente tipados se decodifican automáticamente y se lanzan
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Contraseña incorrecta')
  }
}

// La transmisión en streaming del servidor devuelve un AsyncIterable y admite la interrupción activa mediante AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hola', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Reglas de agrupamiento y envío directo:

- Las llamadas unarias dirigidas a la misma ruta se encolan y, en cuanto se añade la primera entrada, se programa una microtarea para vaciar la cola de forma unificada; cuando el número de entradas en cola o el tamaño en bytes codificados alcanza el límite, se envían inmediatamente de forma anticipada.
- Las llamadas de reintentado que incluyen el encabezado de verificación c, las cargas útiles excesivamente grandes que superan el umbral de bytes por lote y las llamadas de streaming del servidor omiten automáticamente la cola de agrupamiento y lanzan solicitudes PUT independientes, evitando que la cancelación de una solicitud de streaming en el frontend interrumpa accidentalmente llamadas cortas del mismo lote.

## Almacenamiento en caché dinámico de certificados

Para escenarios con múltiples dominios TLS y QUIC, se proporcionan un contrato de carga de certificados y una caché sin bloqueos de un solo núcleo:

- Adaptación desacoplada del almacenamiento: hio_cert_trait::CertLoader no requiere la restricción Send, por lo que su capa inferior puede mantener directamente un pool de conexiones por hilo; load acepta un SNI opcional (cuando no hay SNI puede devolver CertScope::Default) y admite los ámbitos Exact y Wildcard.
- Fusión concurrente y eliminación: hio_cert::CertStore se comparte mediante Rc de un solo núcleo; las cargas en frío concurrentes del mismo dominio se fusionan en una única recuperación desde el origen, controlada por un tiempo de espera; admite políticas de eliminación S3-FIFO y LRU, caché negativa de resultados vacíos y errores, así como limpieza programada en segundo plano.
- Eliminación segura al expirar: cuando se detecta que un certificado ha expirado, se pasa a CertLoader::remove un ExpiredCert que contiene la huella SHA-256 del certificado hoja, evitando así eliminar por error un certificado nuevo en escenarios de renovación concurrente.
- Reutilización entre protocolos: el mismo CertStore genera y almacena en caché las configuraciones de servidor TCP y QUIC mediante resolve_tcp y resolve_quic, respectivamente, según las listas ALPN configuradas, e implementa la interfaz SniResolve para integrarse directamente con el apretón de manos TLS.

## Cierre elegante y reinicio sin interrupciones

### Señales de apagado y vaciado de conexiones

El servidor escucha las señales de interrupción y terminación a través de hio_signal::ShutdownFlag (Server::with_shutdown_flag o la fachada Server::with_ctrl_c):

- Al recibir la señal, deja de aceptar inmediatamente nuevas conexiones, despierta las conexiones largas inactivas y las cierra; simultáneamente, envía tramas GOAWAY a las conexiones HTTP/2 y HTTP/3 activas para notificar a los clientes que migren.
- Espera a que las solicitudes en curso y los flujos activos finalicen de forma natural dentro del intervalo de drain_timeout; tras el tiempo de espera, libera ordenadamente las conexiones restantes y finaliza el proceso.

### Reinicio en caliente en Linux en conjunto con systemd

Diseñado para una arquitectura de bucle de eventos independiente por núcleo en Linux, implementa un reinicio en caliente sin pérdida de paquetes mediante la colaboración de hio_restart y hio_quic_dcid:

- Desvío en el kernel y migración TCP: cada núcleo de trabajo escucha el puerto mediante SO_REUSEPORT; en Linux, KernelRouter crea una tabla de mapeo compartida y monta BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); una vez lista la nueva instancia, cambia la generación active_gen para que las nuevas conexiones entren en el nuevo proceso y, junto con net.ipv4.tcp_migrate_req, migra las conexiones de handshake que aún no han sido aceptadas mediante accept.
- Enrutamiento QUIC basado en DCID: el servidor QUIC codifica el número de versión mágico, el número de generación y el número del núcleo de trabajo en el identificador de conexión de destino DcidRoute; durante la ventana de actualización, el programa eBPF entrega los paquetes de handshake de encabezado largo a la nueva generación y los paquetes de datos de encabezado corto que llevan la generación antigua al núcleo correspondiente del proceso anterior; este último colabora enviando un GOAWAY de HTTP/3 para guiar la migración del cliente.
- Proceso coordinado con systemd: la unidad de servicio utiliza el modo Type=notify, SdNotify informa a systemd de los estados Ready, Reloading y Stopping, y tras transferir los descriptores de archivo de la tabla de mapeo BPF a través de un socket de dominio Unix, notifica a la instancia anterior que vacíe sus recursos.
- Reversión para máquinas de desarrollo y entornos restringidos: en macOS o en entornos sin permisos CAP_BPF / CAP_NET_ADMIN, se degrada automáticamente a la transferencia de los descriptores de archivo de escucha mediante SCM_RIGHTS en sockets de dominio Unix (handoff_listener), combinada con GOAWAY para completar el vaciado de las conexiones.
