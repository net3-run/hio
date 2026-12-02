# hio_ctrl_c

Interfaces de terminal, loops de jogos ou programas de renderização normalmente não conseguem `.await` no meio de um quadro; quando o processo recebe `Ctrl+C`, é interrompido no meio da saída antes que o estado do terminal tenha tempo de ser restaurado.

`hio_ctrl_c` instala um listener de sinal de uso único no runtime [hio](https://crates.io/crates/hio), registrando `Ctrl+C` (e `SIGTERM` em Unix) em um lanche livre de travas compartilhável entre núcleos; o código de aplicação só precisa fazer polling após cada quadro.

Interceptar o sinal apenas adia o momento da terminação; não suplica a solicitação de saída: uma vez detectado o sinal, cabe ao chamador decidir se restaura o terminal, salva o progresso ou sai diretamente.

## Uso

Veja o código de demonstração em [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Comando de execução: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Aguarda Ctrl+C e relata o resultado
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` deve ser executado dentro do runtime hio; retornar `false` indica que não há runtime ativo, e o comportamento padrão do sistema operacional permanece inalterado.

### Polling no loop de quadros

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Desenha um quadro e verifica se recebeu uma interrupção
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` realiza apenas uma leitura acquire, sem alocação nem trava; pode ser chamado a cada quadro no caminho crítico.

### Notificação entre núcleos

`flag()` retorna o `hio::signal::ShutdownFlag` subjacente; cloná-lo custa apenas um incremento de contagem de referência e pode ser entregue a outros núcleos de execução ou threads bloqueantes para polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Passa a flag para outros núcleos que precisam perceber a saída
  while !flag.hit() {
    // ...
  }
}
```

### Executar uma limpeza antes de sair

`watch_with` invoca o fechamento na primeira vez que um sinal é recebido; é adequado para restaurar o terminal, descartar buffers em disco ou imprimir estatísticas; sinais repetidos não redefinem o gatilho.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Restaura o terminal, salva o progresso
  }));
  // Loop principal
}
```

Para monitorar simultaneamente `SIGTERM` em Unix, use `watch_shutdown` ou `watch_shutdown_with`.

## Interface

### CtrlC

Lanche clonável e ponto de entrada do listener.

- `CtrlC::new()`: cria um lanche em estado ocioso, sem instalar um manipulador de sinais.
- `watch()`: instala um listener de `Ctrl+C` no runtime hio atual e retorna se a instalação foi bem-sucedida.
- `watch_shutdown()`: monitora adicionalmente `SIGTERM` em Unix; no Windows, apenas `Ctrl+C`.
- `hit()`: indica se o lanche foi acionado por um sinal ou por uma solicitação manual.
- `set()`: aciona manualmente; útil para testes, teclas personalizadas ou reencaminhar outras fontes de saída.
- `flag()`: clona o `ShutdownFlag` subjacente para polling por outros núcleos.

Cada chamada a `watch` / `watch_shutdown` instala uma tarefa de escuta independente, vinculada ao runtime atual e mantida ao longo do ciclo de vida do runtime.

### watch_with e watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instala o listener no runtime atual e executa `on_signal` uma única vez na primeira recepção de sinal. O fechamento roda na tarefa de sinais e não pode bloquear; para limpeza assíncrona, desperte a tarefa de negócio por meio de um canal.

Retorna `false` quando não há runtime hio ativo; o listener não foi instalado.

## Relação com hio::signal

O lanche reutiliza diretamente `hio::signal::ShutdownFlag`, sem um segundo conjunto de canais ou travas:

- `CtrlC` é apenas um encapsulamento fino de `ShutdownFlag`, responsável por localizar o driver do runtime atual em `watch`.
- O backend de sinais, a deduplicação e a notificação entre núcleos são fornecidos por `hio::signal`; este crate não registra nenhum estado global.
- Suporta Unix e Windows; outros alvos geram erro em tempo de compilação.
