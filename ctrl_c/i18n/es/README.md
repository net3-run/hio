# hio_ctrl_c

Las interfaces de terminal, los bucles de juego o los programas de renderizado normalmente no pueden ejecutar `.await` a mitad de un frame; cuando el proceso recibe `Ctrl+C`, se mata a mitad de la salida sin tiempo para recuperar el estado de la terminal.

`hio_ctrl_c` instala un monitor de señales de un solo uso para el runtime de [hio](https://crates.io/crates/hio), registrando `Ctrl+C` (y `SIGTERM` en Unix) en un latching sin bloqueo compartible entre núcleos; el código de negocio solo necesita hacer polling al final de cada frame.

Interceptar la señal solo retrasa el momento de la terminación, no absorbe la solicitud de salida: tras detectar la señal, el llamador decide si recuperar la terminal, guardar el progreso o salir directamente.

## Uso

El código de demostración se encuentra en [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Comando de ejecución: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Espera Ctrl+C e informa el resultado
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

`watch()` debe ejecutarse dentro del runtime de hio; si devuelve `false` indica que no hay un runtime activo, en cuyo caso el comportamiento predeterminado del sistema operativo permanece sin cambios.

### Polling en el bucle de frames

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Dibuja un frame y luego comprueba si se recibió una interrupción
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` solo realiza una lectura acquire, no hace memoria ni usa locks; puede llamarse en cada frame de la ruta crítica.

### Notificación entre núcleos

`flag()` devuelve el `hio::signal::ShutdownFlag` subyacente; clonarlo tiene un costo de un incremento de referencia y puede pasarse a otros núcleos de ejecución o hilos bloqueados para que hagan polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Pasa el flag a otros núcleos que necesiten detectar la salida
  while !flag.hit() {
    // ...
  }
}
```

### Limpieza única antes de la salida

`watch_with` invoca el closure la primera vez que se recibe una señal; es ideal para recuperar la terminal, volcar a disco o imprimir estadísticas. Señales repetidas no lo disparan de nuevo.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Recupera la terminal y guarda el progreso
  }));
  // Bucle principal
}
```

Si se necesita monitorizar también `SIGTERM` en Unix, utilizar `watch_shutdown` o `watch_shutdown_with`.

## API

### CtrlC

Latching clonable y punto de entrada para la monitorización.

- `CtrlC::new()`: crea un latching inactivo, sin instalar un manejador de señales.
- `watch()`: instala un monitor de `Ctrl+C` en el runtime hio actual y devuelve si la instalación fue exitosa.
- `watch_shutdown()`: además de `Ctrl+C`, monitoriza `SIGTERM` en Unix; en Windows solo monitoriza `Ctrl+C`.
- `hit()`: indica si el latching ha sido activado por una señal o una solicitud manual.
- `set()`: activa manualmente el latching; útil para pruebas, teclas personalizadas o retransmisión de otras fuentes de salida.
- `flag()`: clona el `ShutdownFlag` subyacente para que otros núcleos puedan hacer polling.

Cada llamada a `watch` / `watch_shutdown` instala una tarea de monitorización independiente, vinculada al runtime actual y persistente durante todo su ciclo de vida.

### watch_with y watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instala un monitor en el runtime actual y ejecuta `on_signal` una única vez al recibir la señal por primera vez. El closure se ejecuta en la tarea de señales y no debe bloquear; si la limpieza es asíncrona, se debe despertar la tarea de negocio a través de un canal.

Devolver `false` indica que no hay un runtime hio activo y el monitor no se instaló.

## Relación con hio::signal

El latching reutiliza directamente `hio::signal::ShutdownFlag`; no hay un segundo conjunto de canales ni locks:

- `CtrlC` es solo un envoltorio fino sobre `ShutdownFlag`, encargado de localizar el driver del runtime actual durante `watch`.
- El backend de señales, la deduplicación y la activación entre núcleos los proporciona `hio::signal`; este crate no registra ningún estado global.
- Compatible con Unix y Windows; otros objetivos producen un error en tiempo de compilación.
