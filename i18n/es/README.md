# hio

Runtime asíncrono multipaquete de un hilo por núcleo y bajo consumo de memoria, diseñado específicamente para motores de almacenamiento y transmisión de red multipath.

Cada núcleo de ejecución opera de forma independiente con un bucle de eventos y una piscina de memoria privados; en el camino crítico se eliminan las operaciones atómicas y la contención de bloqueos, y tras la subsanación de las puntas de alta concurrencia se devuelve automáticamente la memoria física inactiva al sistema operativo.

## Evaluación de rendimiento

Compilación nativa en 11 máquinas reales, comparada en la misma máquina con `tokio`, `smol`, `compio`, `monoio` y diversas bibliotecas de canales, colas y buffers de bytes; cubre Linux (x86_64, aarch64), macOS y Windows, con un total de 103 escenarios comparables. La ratio de aceleración media geométrica de todos los escenarios es ×1.4 (un valor mayor que 1 indica que hio es más rápido):

| Plataforma | Nº de equipos | Aceleración media geométrica |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Las primitivas de sincronización (×6.6), la resolución de nombres de dominio (×4.4), los temporizadores (×3.8), las señales (×3) y la derivación de tareas (×2.6) lideran; los canales, la red y el cliente de solicitudes ya han igualado el punto de referencia (×1); solo la tabla de ranuras (×0.7) sigue rezagada. Las mejoras propuestas se registran en [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Para el resumen por categorías, la comparación por escenarios y los detalles por subcomponentes, véase el [informe de evaluación](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Características principales

- Planificación de un solo núcleo: cabecera de tarea con contador sesgado de 56 bytes, anillo fijo de preparados de 2 KB con lista enlazada de desbordamiento intrusiva, rueda temporal jerárquica con mapa de bits de 4 KB, memoria residente por núcleo inferior a 64 KB y cero instrucciones atómicas en la ruta caliente.
- Recuperación elástica de páginas físicas: la tabla de ranuras de bitmaps duales para micropáginas de 4 KB, junto con el `PagedGenSlab` sin discriminadores y un límite inferior monótono por generación para evitar falsos positivos, permite que el grupo de búferes de alineación de páginas de cinco niveles devuelva automáticamente la memoria física según un nivel de agua deslizante. Combinado con el módulo `idle` de `hio_tcp`, en Linux cada una de las 20 000 conexiones TCP inactivas ocupa solo 15 bytes en el montón (311.2 KiB en total; véanse [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) y [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) para más detalles).
- Drivers nativos para todas las plataformas: Linux usa `io_uring` de forma predeterminada en núcleos modernos (5.1+) y preserva la descarga al kernel; en núcleos antiguos o contenedores restringidos retrocede automáticamente a `epoll`. Puede especificarse mediante `RuntimeBuilder::backend` / `Backend` o `HIO_LINUX_BACKEND`, y el backend real se consulta a través de `Runtime::backend()`; macOS adapta los niveles de servicio de núcleos de alto rendimiento y bajo consumo y las sugerencias de bytes de eventos; Windows integra la detección de actividad con cero bytes y el anillo de entrada/salida sin hilos. Cada plataforma se compila de forma aislada en paquetes independientes.
- Ajuste adaptativo por plataforma: en tiempo de compilación se detecta el modo de bajo consumo, la cuota de CPU de cgroup y los nodos NUMA locales; se cambia automáticamente a espera por interrupción, se evita el uso de hilos de sondeo del kernel y se asignan colas circulares en el nodo local. Los hilos de bloqueo se degradan según la plataforma (nivel de servicio en segundo plano en macOS, EcoQoS en Windows, limitación al conjunto de núcleos de eficiencia energética en Linux); puede sobrescribirse mediante `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Fragmentación ortogonal de capacidades: base de red, transmisión por flujo, datagramas, dominios de conectores locales, lectura y escritura de archivos, resolución de nombres, transporte cifrado y peticiones de hipertexto están desacopladas entre sí; las características se activan bajo demanda y los módulos no habilitados tienen cero coste de compilación.
- Cesión de propiedad pura: pila completa basada en cesión de propiedad y modelo de copia cero con ventana administrada; los flujos cifrados emplean cifrado y descifrado in situ sin doble búfer y admiten descargado al kernel; el motor de peticiones usa claves de sitio en línea y escaneo vectorial a ancho de palabra.

## Estructura de paquetes por capas

El espacio de trabajo se organiza en capas según las dependencias: contrato, base, fundamentos POSIX, backend, planificación, dominio y protocolo, aplicación y fachada; además, cuenta con un conjunto de pruebas de evaluación multi-entorno de ejecución. Cada capa solo depende de la inferior, y sus componentes pueden publicarse de forma independiente.

1. Capa de contratos: `hio_trait` (protocolo de descomposición de buffers, topología de hardware, despertar entre núcleos y rasgos de driver ortogonales).
2. Capa base: `hio_slab` (listas enlazadas intrusivas y tabla de ranuras de micropáginas), `hio_buf` (descomposición de punteros crudos, buffers de fragmentos no atómicos, cinco niveles de memoria pool y combinadores de flujo genéricos), `hio_queue` (anillo de memoria compartida sin bloqueo entre procesos, tabla de ranuras con lock de secuencia y sincronización de espera por dirección).
3. Capa base POSIX: `hio_posix` (encapsulación POSIX compartida por los backends de Linux y macOS), `hio_linux_sys` (primitivas de sistema compartidas por los dos bucles de eventos de Linux), `hio_fsblock` (motor de archivos bloqueante que genera el reenvío de conductores de archivos mediante `fs_driver_impl!`), `hio_reactor` (motor de listo compartido por los dos bucles de eventos POSIX, que genera el reenvío de conductores de sockets mediante `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` y `uds_driver_impl!`).
4. Capa de backends: `hio_uring` (conexión directa a los anillos de `io_uring` sin envoltura; los esperadores multi-shot comparten la máquina de estados `multishot`), `hio_linux` (adaptación automática entre `io_uring` y `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, el backend de pruebas de caos determinista en memoria pura `hio_mock` y el backend bare-metal `hio_bare`. Los drivers de sockets y archivos de `hio_epoll` y `hio_mac` se generan mediante macros de la capa base; solo se conservan el bucle de eventos, los handles públicos y las llamadas al sistema de la plataforma.
5. Capa de planificación: `hio_exec` (bucle de eventos de un solo núcleo y pool de bloqueo con inicio perezoso), `hio_sync` (primitivas de sincronización en línea en pila, sin asignación en heap), `hio_mesh` (malla de canales entre núcleos con asignación perezosa bajo demanda), `hio_chan` (canales bloqueantes y asincrónicos sin bloqueo).
6. Capa de dominio y protocolos: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` y `hio_req`, así como `hio_http_base` compartida entre cliente y servidor (sintaxis de campos comunes a HTTP/1.1, HTTP/2 y HTTP/3, Huffman y enteros con prefijo), `hio_h2` (HPACK, codificación y decodificación de tramas RFC 9113 y puerta de difusión generacional monohilo) y `hio_http1` (escaneo SIMD de bytes de control, tabla de tokens RFC 9110, división de líneas de campos, ventana de lectura anticipada y decodificación chunked).
7. Capa de aplicación: `hio_srv` (servidor HTTP/1.1, HTTP/2 y HTTP/3), `hio_srv_mw` (middleware HTTP genérico: IP de cliente fiable, CORS, límite de tamaño del cuerpo de la solicitud y tiempo de ejecución de la solicitud), `hio_restart` (transición sin interrupciones del escuchador y desvío mediante eBPF), `hio_quic` (transporte QUIC), `hio_quic_dcid` (formato del ID de conexión de destino de QUIC, compartido entre la pila en modo de usuario y el enrutamiento de reinicio mediante eBPF), `hio_h3` (HTTP/3 y QPACK), `hio_api_core` (núcleo RPC de código instrucción en un solo núcleo), `hio_api_cookie` (middleware y extractor de cookies de dispositivo), `hio_api_captcha` (extractor de credenciales de reintentos de captcha), `hio_api_gen` (escaneo de API sin macros y generación de código), `hio_cert` (caché dinámica de certificados en un solo núcleo) y `hio_cert_trait` (contrato de carga de certificados).
8. Capa de fachada: `hio_macro` (macros de procedimiento puramente de la biblioteca estándar y sin dependencias) y la fachada de ensamblaje estático de nivel superior `hio` (tanto el nombre del paquete como el de la biblioteca son `hio`; los ajustes internos y los símbolos de interconexión se ocultan con `#[doc(hidden)]`).
9. Suite de evaluación: `hio_bench` (benchmark de rendimiento entre runtimes) y `hio_bench_mem` (prueba de memoria de conexiones inactivas en proceso aislado).

## Uso e interfaz

El desglose de tareas y la evolución de la arquitectura se detallan en [issue](https://atomgit.com/net3/hio/tree/main/issue). El nombre del paquete Fachada es `hio`, y el nombre de la biblioteca es `hio`.

Por defecto, la fachada activa `macro`, `epoll` y `uring`; el ejemplo de un solo núcleo siguiente requiere habilitar la característica `req` (que incluye implícitamente `tcp`, `dns`, `tls` y `fs`), mientras que el ejemplo multinúcleo requiere habilitar `tcp`.

La fachada también expone `hio::slab` (tabla de ranuras genérica), `hio::http` (sintaxis y codificación/decodificación del formato de cable) y `hio::mock` (backend de pruebas determinista); las implementaciones de protocolo y las pruebas pueden reutilizarlos directamente, sin necesidad de conectar a paquetes de nivel inferior.

Ejemplo mínimo de ejecución por un solo núcleo:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Crea un cliente y emite una solicitud HTTPS, leyendo el cuerpo de respuesta completo
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Interfaz de conveniencia

La fachada `hio::tcp` añade funciones cómodas basadas en el núcleo actual, eliminando la creación manual de `NetCore`:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: enlaza una dirección de escucha en el núcleo del runtime actual; la segunda activa la reutilización de direcciones.
- `connect`: conecta a una dirección numérica.
- `connect_host` (requiere la característica `dns`): conexión directa a partir de literales de IP; los nombres de dominio se resuelven alternando entre A y AAAA, y se compite de forma escalonada contra cada dirección. Las direcciones fallidas o muertas solo suponen una fracción de un RTT de pérdida.
- `hio::current_resolver` / `hio::try_current_resolver`: obtienen el analizador por hilo del núcleo actual.

Interfaz de conveniencia para búferes y archivos:

- `hio::buf::ReadRentExt::append(buf)`: lee directamente en la capacidad restante de `Vec` y extiende la longitud; si la capacidad libre es cero, devuelve `Ok(0)` sin generar asignaciones intermedias.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: la escritura posicionada pasa a un receptor compartido; el backend envía por desplazamiento explícito y las escrituras de múltiples intervalos disjuntos pueden estar simultáneamente en vuelo.

Ejemplo de escucha simétrica multinúcleo (cero sobrecoste de colas inter-núcleo):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Vincula y reutiliza la dirección de escucha
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Recepción de la ventana gestionada, seguida de una reescritura idéntica (`write` adapta automáticamente la copia cero según el tamaño de la carga útil)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
