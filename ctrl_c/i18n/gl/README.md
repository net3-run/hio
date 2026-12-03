# hio_ctrl_c

As interfaces de terminal, os ciclos de xogo ou os programas de renderizado normalmente non poden usar `.await` no medio dun cadro; cando o proceso recibe `Ctrl+C`, é terminado directamente a meio da saída, sen tempo para restaurar o estado do terminal.

`hio_ctrl_c` instala un monitor de sinais dunha soa vez no tempo de execución [hio](https://crates.io/crates/hio), rexistrando `Ctrl+C` (e `SIGTERM` en Unix) nun latch sen bloqueos compartible entre núcleos; o código de negocio só ten que realizar unha comprobación periódica ao rematar cada cadro.

Interceptar o sinal só atrasa o momento da terminación, non engole a solicitude de saída: detectado o sinal, o chamador decide restaurar o terminal, gardar o progreso ou sair directamente.

## Uso

Véxase o código de demostración en [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Comando de execución: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Agarda por Ctrl+C e informa do resultado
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

`watch()` debe executarse dentro dun tempo de execución hio; se devolve `false`, significa que non hai tempo de execución actualmente e o comportamento predeterminado do sistema operativo mantense inalterado.

### Comprobación periódica no ciclo de cadros

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Dibuixa un cadro, despois comprobar se se recibiu unha interrupción
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` realiza unha soa lectura acquire, sen asignacións nin bloqueos; pode chamarse cada cadro no camiño crítico.

### Notificación entre núcleos

`flag()` devolve o `hio::signal::ShutdownFlag` subxacente; o custo de clonar é unha soa contaxe de referencia, e pode entregarse a outros núcleos de execución ou liñas en bloqueo para que realicen comprobación periódica.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Entrega a flag a outros núcleos que necesiten detectar a saída
  while !flag.hit() {
    // ...
  }
}
```

### Executar unha limpeza antes da saída

`watch_with` chama o pechido cando se recibe o sinal pola primeira vez; é axeitado para restaurar o terminal, escribir no disco ou mostrar estatísticas; os sinais repetidos non o volverán disparar.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Restaura o terminal, garda o progreso
  }));
  // Bucle principal
}
```

Se é preciso monitorizar tamén `SIGTERM` en Unix, úsense `watch_shutdown` ou `watch_shutdown_with`.

## Interface

### CtrlC

Latch clonable e punto de entrada do monitor.

- `CtrlC::new()`: crea un latch inactivo, sen instalar ningún manexador de sinais.
- `watch()`: instala un monitor de `Ctrl+C` no tempo de execución hio actual e devolve se a instalación foi exitosa.
- `watch_shutdown()`: monitoriza tamén `SIGTERM` en Unix; en Windows só monitoriza `Ctrl+C`.
- `hit()`: se o latch foi colocado por un sinal ou por solicitude manual.
- `set()`: coloca manualmente o latch; útil para probas, teclas personalizadas ou reenviar outras fontes de saída.
- `flag()`: clona o `ShutdownFlag` subxacente para que outros núcleos realicen comprobación periódica.

Cada chamada a `watch` / `watch_shutdown` instala unha tarefa de monitor independente; a tarefa pertence ao tempo de execución actual e mantense durante o seu ciclo de vida.

### watch_with e watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instala o monitor no tempo de execución actual e executa `on_signal` unha soa vez cando se recibe o sinal pola primeira vez. O pechido execútase na tarefa de sinais e non pode bloquear; se se necesita limpeza asíncrona, debe despertarse a tarefa de negocio a través dun canle.

Se devolve `false`, significa que non hai tempo de execución hio actualmente e o monitor non se instalou.

## Relación con hio::signal

O latch reutiliza directamente `hio::signal::ShutdownFlag`, sen un segundo conxunto de canles nin bloqueos:

- `CtrlC` é só unha envoltura fina sobre `ShutdownFlag`, encargándose de encontrar o controlador do tempo de execución actual durante `watch`.
- O backend de sinais, a deduplicación e a notificación entre núcleos son proporcionados por `hio::signal`; este crate non rexistra ningún estado global.
- Compatible con Unix e Windows; outros obxectivos dan erro en tempo de compilación.
