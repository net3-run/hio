# hio_api

Framework de HTTP unificado (HTTP/1.1, HTTP/2, HTTP/3), cache dinâmico de certificados e processamento em lote por streaming, baseado no tempo de execução assíncrono thread-local do hio e na codificação/decodificação binária por colunas do [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

As requisições RPC adotam uniformemente PUT; entrada, saída e erros de negócio usam codificação icode; uma única requisição suporta chamadas concorrentes multiplexadas e streaming push do lado do servidor, e a varredura por convenção pura sem macros gera automaticamente enums incrementais e módulos de chamada do lado do navegador.

## Objetivos de projeto

- Servidor multiprotocolo unificado: fornece HTTP/1.1 por padrão, ativa sob demanda via features TLS, HTTP/2 e QUIC totalmente próprio, HTTP/3, expondo abstrações consistentes de roteamento e resposta por streaming.
- Arquitetura thread-local sem locks: segue o modelo de event loop exclusivo por núcleo do hio; o caminho crítico não introduz locks entre núcleos, operações atômicas nem boxing de despacho dinâmico; a cadeia de middlewares é monomorfizada em tempo de compilação.
- Processamento em lote agrupado e streaming multiplexado: suporta montagem de middlewares independentes em rotas; chamadas concorrentes da mesma rota são empacotadas em um único PUT; o servidor executa concorrentemente e escreve os frames de volta na ordem de conclusão via framing explícito, além de suportar streaming push contínuo do servidor para uma única chamada.
- Mecanismo de barreira de escrita de cabeçalho: o gerador de código faz varredura em tempo de compilação das assinaturas de interface verificando a presença de SetCookie ou SetHeader e gera RpcHandler::writes_head; o servidor retém a emissão dos cabeçalhos de resposta até que todas as chamadas de escrita de cabeçalho terminem, em seguida junta os cabeçalhos e retoma a saída por streaming.
- Cache dinâmico de certificados lock-free em núcleo único: carrega sob demanda por SNI e agrega requisições concorrentes; suporta compartilhamento de curinga e callbacks de expiração; a mesma instância de cache emite configurações de servidor TCP e QUIC por ALPN respectivamente.
- Geração de código por convenção pura sem macros: usa parsing de sintaxe Rust para varrer diretórios de convenção e funções assíncronas públicas; mantém incrementalmente enums de funções com numeração nunca reutilizada e despachadores; gera módulos JS com tree-shaking sob demanda e declarações de tipos completas alinhadas ao [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Agrupamento automático imperceptível e retry de captcha: o runtime do navegador executa microtarefas de agrupamento automático por rota; chamadas de streaming do lado do servidor são enviadas independentemente e suportam cancelamento; quando um status code de captcha é disparado, não se agrupa em popup — cada chamada é reenviada independentemente e as credenciais são retornadas via cabeçalhos da requisição.
- Reinício sem interrupção e encerramento gracioso: integra ShutdownFlag para sinalização de drenagem; oferece workflow de reinício a quente com zero perda de pacotes compatível com systemd no Linux, cobrindo migração TCP e roteamento no kernel QUIC baseado em codificação DCID.

## Divisão de módulos

O diretório api retém apenas o suite RPC de alto nível:

- api/core (hio_api_core): núcleo de processamento em lote por streaming baseado em icode; define framing explícito de resposta, status codes de State, contexto de requisição Ctx e leitura de propriedades, cache de extratores por lote, barreira de escrita de cabeçalho RpcHandler::writes_head e StreamTx.
- api/cookie (hio_api_cookie): middleware de Cookie de dispositivo e extrator DeviceId; um único Cookie i carrega identificador de tamanho fixo e data de emissão.
- api/captcha (hio_api_captcha): extrator de credenciais de retry de captcha; decodifica base64url sem padding no cabeçalho c.
- api/gen (hio_api_gen / hio-api-gen): ferramenta de linha de comando de varredura de sintaxe Rust e geração de código; analisa argumentos com base em clap_args; produz enum Func incrementalmente estável, despachador do servidor, módulos de codificação/decodificação front-end e declarações de tipos.
- api/js: runtime do lado do navegador _.js; fornece fila de agrupamento automático de microtarefas, parsing de frames por streaming, retry independente de captcha e hooks de status code.

## Ergonomia do back-end

### Definição de interface por convenção pura sem macros

Seguindo a convenção de diretórios do [hpc](https://github.com/i18n-site/hpc), a varredura dos submódulos públicos na raiz corresponde a grupos de rota; funções assíncronas públicas dentro dos submódulos são expostas diretamente como interfaces, sem necessidade de macros de processo nas funções de negócio.

Por exemplo, o mapeamento de diretórios é o seguinte:

- pub mod pub_api em api/mod.rs é exposto como módulo de rota gen::pub_api
- pub async fn signin em api/auth.rs é exposto como interface dentro desse grupo

Os parâmetros são distinguídos automaticamente por tipo na etapa de parsing de sintaxe:

- Primitivas de framework e handles, incluindo &Ctx, SetCookie, SetHeader e StreamTx, não entram na lista de parâmetros do front-end.
- Extratores são declarados uniformemente via Ext, por exemplo Ext(user): Ext<AuthUser>; tipos de negócio usam caminho completo, como Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>, extraídos automaticamente pelo contexto do servidor.
- Todos os demais parâmetros são mapeados na ordem de declaração como argumentos da chamada front-end, transmitidos integralmente via codificação icode.

Exemplo de escrita de função de negócio:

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

// Chamada unária: omita o segundo parâmetro de tipo genérico quando não houver tipo de erro personalizado
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Extrator personalizado e erro de negócio com tipo forte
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

// Interface de escrita de cabeçalho de resposta: quando a assinatura contém SetCookie ou SetHeader, marcar como true em writes_head no código gerado
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Retorna status code de captcha com payload challenge opcional
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Erros de negócio são convertidos automaticamente para frame de erro com tipo forte via ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Streaming push do lado do servidor: envia itens continuamente via StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Quando o cliente se desconecta, send retorna erro; encerra imediatamente e libera a task upstream
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extratores e cache por lote

Chamadas concorrentes no mesmo lote compartilham o contexto de requisição Ctx; extratores personalizados que implementam Extract são cacheados por TypeId no contexto thread-local dentro do mesmo lote, evitando que múltiplas subchamadas concorrentes consultem repetidamente o estado de login ou o banco de dados.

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
      // Aborta diretamente a subchamada atual com o status code do framework
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barreira de escrita de cabeçalho e execução concorrente

Os cabeçalhos de resposta HTTP devem ser emitidos antes do primeiro chunk do corpo de resposta; caso contrário, o servidor não conseguirá mais enviar Set-Cookie.

O gerador de código produz RpcHandler::writes_head(&self, func_id: u32) -> bool com base na assinatura da função de negócio; o servidor alterna o modo de saída conforme a presença de chamadas de escrita de cabeçalho no lote:

- Em lotes normais sem interfaces de escrita de cabeçalho, o middleware externo escreve os cabeçalhos e emite imediatamente os cabeçalhos de resposta HTTP; as subchamadas executam concorrentemente e escrevem os frames de volta na ordem de conclusão.
- Quando um lote inclui interfaces de cabeçalho de escrita, todas as subchamadas ainda são iniciadas simultaneamente, mas a liberação dos cabeçalhos de resposta HTTP é adiada até que todas as interfaces de cabeçalho de escrita sejam concluídas; os quadros de chamadas comuns concluídos primeiro são retidos em um buffer de memória. Quando a última interface de cabeçalho de escrita é concluída ou encerrada antecipadamente, os cabeçalhos de resposta são mesclados e enviados de imediato, após o que o buffer é esvaziado e a saída em streaming direto é retomada.

### Roteamento, middlewares e inicialização

O roteamento emprega montagem genérica em cadeia, suportando a coexistência de roteamento HTTP comum e roteamento de lote em grupo; todos os roteamentos e middlewares são combinados por monomorfização em tempo de compilação, sem sobrecarga de despacho dinâmico. As camadas são envolvidas de dentro para fora na ordem de registro, de modo que as camadas registradas posteriormente ocupam a posição mais externa e recebem as requisições primeiro.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grupo público: monta o middleware de cookie de identificação do dispositivo
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grupo de autenticação: é possível acoplar middlewares independentes conforme a necessidade antes de integrá-los ao roteamento principal
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Roteamento HTTP comum
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware externo comum
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // O cookie de dispositivo em origem cruzada requer habilitação explícita de credenciais
        .with_credential(true)
        // O cabeçalho de reenvio de captcha precisa ser explicitamente liberado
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

O `hio_srv::Server` de baixo nível oferece pontos de entrada explícitos `Server::on(core, addr)` e `Server::with_listener(listener)`. Ao habilitar o recurso h3, é possível usar `with_alt_svc` e `serve_h3(app, h3_cfg)` para servir simultaneamente HTTP/1.1, HTTP/2 e HTTP/3 na mesma porta, compartilhando o mesmo conjunto de roteamento, middlewares e sinal de encerramento.

### Middlewares e utilitários de requisição

Com base em [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) e [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), foram extraídos middlewares e extratores locais a threads. O cookie de dispositivo é fornecido por `hio_api_cookie`, os middlewares HTTP genéricos por `hio_srv_mw` e as credenciais de captcha por `hio_api_captcha`:

- CookieI: utiliza apenas um cookie i, cujo valor é um identificador de dispositivo de dezesseis bytes mais uma data de emissão de quatro caracteres de comprimento fixo; se ausente ou inválido, gera bytes aleatórios, codifica em base64url e emite. Os atributos são HttpOnly, Secure, Path=/ e Partitioned, com validade máxima de quatrocentos dias.
- Renovação automática: se a data de emissão ultrapassar o intervalo de renovação padrão de aproximadamente doze dias, ou estiver no futuro, o mesmo cookie `i` é reemitido com a data de emissão atualizada; requisições dentro do intervalo não escrevem cabeçalhos de resposta. Proxies de borda utilizam os primeiros 22 caracteres como chave de roteamento estável.
- Estratégia de domínio: por padrão, utiliza-se `CookieDomain::AUTO_TLD` para extrair o rótulo de domínio principal final a partir do Host da requisição (o número de rótulos pode ser ajustado com `with_tld_level`); também são suportados `CookieDomain::fixed` para especificar um domínio fixo e `CookieDomain::HOST_ONLY` para aplicar o cookie apenas ao Host atual.
- RealIp: por padrão não confia nos cabeçalhos de proxy; após chamar `.trusted()`, o endereço real do cliente é resolvido na ordem de prioridade CF-Connecting-IP, X-Real-IP e X-Forwarded-For; em caso de ausência de correspondência ou com confiança desabilitada, recorre ao endereço do par da conexão.
- CaptchaToken: lê a credencial de captcha codificada em base64url do cabeçalho de reenvio `c` e a injeta no contexto para verificação pela interface.
- Cors: suporta `CorsOrigin::Any`, `CorsOrigin::Echo` e `CorsOrigin::Fixed`, interceptando automaticamente a pré-viagem OPTIONS e retornando 204; por padrão permite apenas content-type; o cabeçalho de captcha é adicionado via `allow_header(hio_api_captcha::CAPTCHA_HEADER)`.
- BodyLimit: valida o limite máximo de bytes do corpo da requisição na fase de middleware; em caso de excedente, retorna 413 Payload Too Large.
- TraceLog: quando o alvo de log Info correspondente está habilitado, registra método, caminho, código de status, endereço do par e duração em microssegundos para cada requisição.

## Protocolo de linha e códigos de status

### Fragmentação de requisições e respostas

O método da requisição é fixado como PUT; o corpo é um único `CallLi` codificado em icode:

- id_li: lista de números de sequência das chamadas; os números são únicos dentro do mesmo lote
- func_li: lista de números de enumeração de funções
- arg_li: lista de bytes codificados em icode dos parâmetros de entrada correspondentes

A resposta retorna HTTP 200; internamente, nos fluxos DATA de HTTP/1.1 com `Transfer-Encoding: chunked` ou de HTTP/2 e HTTP/3, utiliza-se fragmentação com comprimento explícito; a análise é independente das fronteiras de pacotes da camada de transporte:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Dentro do mesmo lote, diferentes `call_id` são escritos de volta na ordem real de conclusão; interfaces de streaming do lado do servidor emitem múltiplos quadros `StreamItem` consecutivos para o mesmo `call_id`, finalizando com `StreamEnd` ou um quadro de erro. Quando `call_id` é 0, indica erro de nível de lote, como falha de decodificação do lote inteiro ou excedência de limite de quantidade ou volume.

### Definição dos códigos de status

O nível inferior utiliza `u8` para representar o status de uma chamada; o framework reserva os seguintes significados:

- Ok: chamada unitária bem-sucedida; o payload contém os bytes do valor de retorno codificados em icode
- StreamItem: envio em fluxo de um único registro; o payload contém os bytes do tipo da entrada codificados em icode
- StreamEnd: término normal do envio em fluxo; o payload está vazio
- Err: erro retornado pela camada de negócio; o payload contém os bytes do tipo de erro da interface codificados em icode
- Captcha: verificação humano-máquina necessária; o payload contém dados opcionais do desafio de captcha
- NeedSignin: não autenticado ou sessão expirada
- NoPermission: permissão insuficiente
- RateLimit: limite de taxa acionado
- MissFunc: número da função inexistente ou desativado
- ArgsInvalid: falha na decodificação do corpo da requisição, dos parâmetros de entrada ou do cabeçalho de captcha
- BatchLimit: quantidade de chamadas ou volume do payload excedeu o limite por lote
- Internal: erro interno não previsto no servidor
- MiddlewareErr: middleware recusou ou falhou na execução

### Mecanismo de reenvio de captcha

Quando múltiplas subchamadas concorrentes disparam o Captcha simultaneamente, o frontend não mescla os pop-ups de verificação, mas dispara de forma independente a função assíncrona de verificação do usuário registrado para cada call_id; após obter as credenciais, reenvia individualmente uma requisição PUT e transmite a credencial em base64url diretamente ao servidor por meio do cabeçalho HTTP c.

## Geração de código e evolução incremental

### Escaneamento e parâmetros de comando

A ferramenta de linha de comando analisa os parâmetros com base em clap_args e escaneia os módulos e funções públicos no diretório de código-fonte especificado:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parâmetro de posição: caminho do diretório de código-fonte da API Rust (contendo mod.rs ou lib.rs)
- --rs: diretório de saída para as enumerações Rust, os bindings de roteamento e o distribuidor gerados
- --js: Diretório de saída para codificação/decodificação de front-end, funções de interface e declarações de tipo geradas
- --runtime: Caminho para importação do tempo de execução de front-end no código gerado; padrão ./_.js
- --icode-pkg: Nome do pacote de tempo de execução básico do icode importado no código gerado; padrão @i18n.site/icode
- --bigint-type: Mapeia os aliases de tipo especificados para codificação/decodificação BigInt (u64n ou i64n); aceita separação por vírgula ou passagem repetida

### Geração incremental e estável de enumerações e estruturas de parâmetros de entrada

A cada varredura, os arquivos gerados existentes são lidos primeiro, alinhando os números originais pelo nome completo da função; funções novas recebem numeração sequencial, funções removidas mantêm o número como marcador em comentário, jamais reutilizado, e, se uma função de mesmo nome for restaurada futuramente, o número original continua sendo usado, garantindo compatibilidade de protocolo entre versões durante implantação gradual e reinicialização a quente:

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

Para os parâmetros de entrada de funções de negócio, exceto os parâmetros do framework, aplicam-se automaticamente as seguintes regras:

- Sem parâmetros de negócio, um payload vazio é enviado diretamente, sem gerar estrutura adicional.
- Quando o único parâmetro de negócio já é uma estrutura personalizada, essa estrutura é reutilizada diretamente.
- Parâmetros de entrada únicos escalares, de contêiner ou de enumeração, bem como funções com múltiplos parâmetros, sintetizam automaticamente no arquivo gerado uma estrutura de entrada oculta, carregando assim a anotação de metadados do icode, o que facilita a adição futura de parâmetros opcionais ao final sem quebrar a compatibilidade com clientes antigos.
- Se uma função de negócio receber parâmetros como &str ou &[u8], a estrutura de entrada gerada carrega automaticamente parâmetros de tempo de vida e decodifica por empréstimo sem cópia a partir do buffer da requisição; parâmetros Option consecutivos no final recebem automaticamente a marca de valor padrão do icode.

### Rastreamento e validação de alcançabilidade de tipos

Partindo dos tipos raiz das interfaces expostas por cada rota, o scanner rastreia, por meio de parâmetros de entrada, valores de retorno, entradas de StreamTx e erros de negócio, estruturas personalizadas, enumerações e aliases de tipo referenciados entre módulos e workspaces:

- Somente tipos efetivamente alcançáveis pela interface são gerados; estruturas de dados internas privadas não são expostas ao front-end.
- Estruturas genéricas são expandidas por monomorfização conforme os argumentos reais da interface; aliases type são mapeados automaticamente de forma transparente.
- Sincroniza os atributos skip e default constante nos campos; se o valor padrão contiver expressões complexas não avaliáveis em tempo estático, um erro é emitido durante a varredura.
- Para tipos inteiros que exigem precisão completa de sessenta e quatro bits, é possível usar --bigint-type para mapear aliases especificados para codificação/decodificação BigInt, evitando a perda de precisão de ponto flutuante de dupla precisão no navegador.
- Se um tipo personalizado alcançável não possuir a derivação Encode ou Decode do icode, a fase de varredura localiza diretamente o caminho do arquivo e emite um erro.

### Estrutura dos artefatos JS e transmissão transparente de comentários

Seguindo o estilo de compilação estática do [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), a geração de código de front-end é implementada em Rust puro, sem depender de tempo de execução Node ou Bun no host:

- Estruturas e tuplas continuam expressas como arrays compactos por posição; em tempo de compilação, combinadores nativos reutilizados são extraídos para os arquivos compartilhados _e.js e _d.js, tipos com assinatura idêntica são reexportados e reutilizados automaticamente, permitindo tree shaking sob demanda pelo empacotador.
- Para estruturas, gera-se simultaneamente um objeto constante de índices de campos, que suporta tanto desestruturação de array quanto acesso a campos por nome via constantes de índice, mantendo custo zero de objetos de encapsulamento.
- Enumerações sem payload geram objetos de constantes inteiras nomeadas; enumerações com payload geram uniões de tuplas discrimináveis; enumerações e estruturas de erro de negócio são vinculadas automaticamente ao decodificador de erros da chamada correspondente.
- Cada arquivo de interface importa as primitivas básicas de chamada de ./_.js, vinculando automaticamente o número da função, o codificador de parâmetros de entrada, o decodificador de parâmetros de saída e o decodificador de erros.
- Produz simultaneamente arquivos de declaração .d.ts completos, usando tuplas nomeadas do TypeScript para preservar todos os nomes de campos, tipos de constantes de índice de campos e definições de variantes de enumeração.
- Extrai comentários de documentação do código-fonte Rust e os transmite automaticamente para funções, parâmetros, estruturas, campos e variantes de enumeração nos arquivos .js e .d.ts gerados.

## Ergonomia do front-end

### Configuração do tempo de execução

O tempo de execução de front-end ./_.js exporta State, StatusError e os seguintes ganchos de configuração de ambiente:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Define o endereço base da interface ou o prefixo de rota
setBase('/api')

// Opcional: ajusta o limite de agrupamento em lote (por padrão, no máximo sessenta e quatro itens e duzentos e cinquenta e seis KiB por lote)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registra a lógica de pop-up assíncrono de código de verificação; cada acionamento é uma chamada separada, sem mesclagem
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registra um gancho global de código de status; o valor de retorno pode ser usado para cancelar a inscrição
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Chamadas de negócio e agrupamento automático em lote

As funções de front-end geradas são equivalentes a funções assíncronas comuns; o tempo de execução mantém uma fila de pendências por rota e permite passar signal e headers por meio de um parâmetro opcional no final:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Chamadas para a mesma rota dentro do mesmo loop de eventos são mescladas automaticamente em um único PUT via microtarefa
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// É possível acessar campos por desestruturação ou por constantes de índice da estrutura, sem objeto de encapsulamento adicional
const [uid, name] = user
console.log(uid, name, user[User.name])

// Erros de negócio fortemente tipados são decodificados automaticamente e lançados
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Senha incorreta')
  }
}

// O push em streaming do servidor retorna AsyncIterable, com suporte a interrupção ativa via AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Olá', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Regras de agrupamento em lote e envio direto:

- Chamadas unárias para a mesma rota entram na fila e, quando o primeiro item é adicionado, uma microtarefa é agendada para descarregar a fila de forma unificada; quando o número de itens da fila ou a quantidade de bytes codificados atinge o limite, o envio é antecipado imediatamente.
- Chamadas de nova tentativa com o cabeçalho de requisição de código de verificação c, payloads excessivamente grandes que excedem o limite de bytes por lote e chamadas de streaming do servidor ignoram automaticamente a fila de agrupamento e iniciam requisições PUT independentes, evitando que o cancelamento de uma requisição de streaming no front-end interrompa por engano chamadas curtas do mesmo lote.

## Cache dinâmico de certificados

Para cenários TLS e QUIC com múltiplos domínios, oferece um contrato de carregamento de certificados e cache sem bloqueio por núcleo único:

- Adaptação de armazenamento desacoplada: hio_cert_trait::CertLoader não exige a restrição Send, e a camada inferior pode manter diretamente pools de conexões locais à thread; load recebe SNI opcional (sem SNI, pode retornar CertScope::Default) e suporta escopos Exact e Wildcard.
- Mesclagem e despejo concorrentes: hio_cert::CertStore é compartilhado via Rc por núcleo único; carregamentos a frio concorrentes para o mesmo domínio são mesclados em uma única ida à origem, controlada por timeout; suporta políticas de despejo S3-FIFO e LRU, cache negativo de resultados vazios e erros, além de limpeza periódica em segundo plano.
- Exclusão segura de expirados: ao detectar certificado expirado, passa-se a CertLoader::remove um ExpiredCert contendo a impressão digital SHA-256 do certificado folha, evitando a exclusão acidental de certificados novos em cenários de renovação concorrente.
- Reutilização entre protocolos: o mesmo CertStore gera e armazena em cache as configurações de servidor TCP e QUIC via resolve_tcp e resolve_quic, respectivamente, conforme as listas ALPN configuradas, e implementa a interface SniResolve para integração direta com o handshake TLS.

## Encerramento gracioso e reinicialização sem interrupção

### Sinais de parada e esvaziamento de conexões

O servidor monitora sinais de interrupção e término por meio de hio_signal::ShutdownFlag (Server::with_shutdown_flag ou a fachada Server::with_ctrl_c):

- Ao receber o sinal, interrompe imediatamente a aceitação de novas conexões, desperta conexões longas ociosas e as encerra; simultaneamente, envia quadros GOAWAY nas conexões HTTP/2 e HTTP/3 ativas para notificar os clientes sobre a migração.
- Aguarda que as solicitações em andamento e os fluxos ativos sejam concluídos naturalmente dentro da janela de drain_timeout; após o tempo limite, encerra de forma ordenada as conexões restantes e sai do processo.

### Reinicialização a quente no Linux em conjunto com o systemd

Voltada para a arquitetura de loop de eventos independente por núcleo no Linux, a reinicialização a quente sem perda de pacotes é implementada pela colaboração entre hio_restart e hio_quic_dcid:

- Segmentação no kernel e migração TCP: cada núcleo de trabalho escuta a porta por meio de SO_REUSEPORT; no Linux, o KernelRouter cria uma tabela de mapeamento compartilhada e monta um BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); após a nova instância ficar pronta, alterna a geração active_gen para que as novas conexões entrem no novo processo e, em conjunto com net.ipv4.tcp_migrate_req, migra as conexões de handshake ainda não retiradas pelo accept.
- Roteamento QUIC baseado em DCID: o servidor QUIC codifica a versão de número mágico, o número da geração e o número do núcleo de trabalho no identificador de conexão de destino DcidRoute; durante a janela de atualização, o programa eBPF entrega os pacotes de handshake de cabeçalho longo à nova geração e encaminha os pacotes de dados de cabeçalho curto com a geração antiga de volta ao núcleo correspondente do processo antigo, que emite o GOAWAY do HTTP/3 para orientar a migração dos clientes.
- Fluxo de colaboração com o systemd: a unidade de serviço utiliza o modo Type=notify, no qual o SdNotify reporta os estados Ready, Reloading e Stopping ao systemd; em seguida, transfere os descritores de arquivo da tabela de mapeamento BPF por meio de um socket de domínio Unix e notifica a instância antiga para esvaziar as conexões.
- Recuo para máquinas de desenvolvimento e ambientes restritos: em sistemas macOS ou em ambientes sem as permissões CAP_BPF / CAP_NET_ADMIN, o sistema reage automaticamente transferindo o descritor de arquivo de escuta por meio de SCM_RIGHTS em sockets de domínio Unix (handoff_listener), combinado com o GOAWAY para concluir o esvaziamento das conexões.
