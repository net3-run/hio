# hio

Runtime asíncrono multipaquete de un hilo por núcleo y bajo consumo de memoria, diseñado específicamente para motores de almacenamiento y transmisión de red multipath.

Cada núcleo de ejecución opera de forma independiente con un bucle de eventos y una piscina de memoria privados; en el camino crítico se eliminan las operaciones atómicas y la contención de bloqueos, y tras la subsanación de las puntas de alta concurrencia se devuelve automáticamente la memoria física inactiva al sistema operativo.

## Características principales

- Planificación de un solo núcleo: cabecera de tarea con contador sesgado de 56 bytes, anillo fijo de preparados de 2 KB con lista enlazada de desbordamiento intrusiva, rueda temporal jerárquica con mapa de bits de 4 KB, memoria residente por núcleo inferior a 64 KB y cero instrucciones atómicas en la ruta caliente.
- Recuperación elástica de páginas físicas: tabla de ranuras de micro-páginas de 4 KB con bitmaps de doble capa y límite inferior de generación monótona para evitar falsos aciertos; la piscina de búferes alineados por página de cinco niveles devuelve automáticamente la memoria física mediante marca de nivel deslizante; cien mil conexiones inactivas consumen menos de 13 MB en espacio de usuario.
- Drivers nativos para todas las plataformas: Linux usa `io_uring` de forma predeterminada en núcleos modernos (5.1+) y preserva la descarga al kernel; en núcleos antiguos o contenedores restringidos retrocede automáticamente a `epoll`. Puede especificarse mediante `RuntimeBuilder::backend` / `Backend` o `HIO_LINUX_BACKEND`, y el backend real se consulta a través de `Runtime::backend()`; macOS adapta los niveles de servicio de núcleos de alto rendimiento y bajo consumo y las sugerencias de bytes de eventos; Windows integra la detección de actividad con cero bytes y el anillo de entrada/salida sin hilos. Cada plataforma se compila de forma aislada en paquetes independientes.
- Ajuste adaptativo por plataforma: en tiempo de compilación se detecta el modo de bajo consumo, la cuota de CPU de cgroup y los nodos NUMA locales; se cambia automáticamente a espera por interrupción, se evita el uso de hilos de sondeo del kernel y se asignan colas circulares en el nodo local. Los hilos de bloqueo se degradan según la plataforma (nivel de servicio en segundo plano en macOS, EcoQoS en Windows, limitación al conjunto de núcleos de eficiencia energética en Linux); puede sobrescribirse mediante `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Fragmentación ortogonal de capacidades: base de red, transmisión por flujo, datagramas, dominios de conectores locales, lectura y escritura de archivos, resolución de nombres, transporte cifrado y peticiones de hipertexto están desacopladas entre sí; las características se activan bajo demanda y los módulos no habilitados tienen cero coste de compilación.
- Cesión de propiedad pura: pila completa basada en cesión de propiedad y modelo de copia cero con ventana administrada; los flujos cifrados emplean cifrado y descifrado in situ sin doble búfer y admiten descargado al kernel; el motor de peticiones usa claves de sitio en línea y escaneo vectorial a ancho de palabra.

## Evaluación de rendimiento

Comparación en la misma máquina con `tokio`, `smol`, `compio`, `monoio` y diversas bibliotecas de canales, colas y búferes de bytes en 11 máquinas reales, cubriendo Linux (x86_64, aarch64), macOS y Windows, con un total de 100 escenarios comparables.

Relación de aceleración media geométrica frente al mejor competidor (mayor que 1 indica que hio es más rápido):

| Plataforma | Número de hosts | Relación de aceleración |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Las primitivas de sincronización, la resolución de nombres de dominio, las señales, los temporizadores y la derivación de tareas lideran con claridad; el eco de paquetes pequeños de red y la tabla de ranuras siguen por detrás, y las diferencias y puntos de mejora están registrados en [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Los resúmenes por categoría, las comparaciones por escenario y los detalles por máquina se encuentran en el [informe de evaluación](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Estructura de paquetes por capas

El proyecto incluye 31 miembros de espacio de trabajo: seis capas y la capa base POSIX, con un total de 30 crates de núcleo, más el suite de evaluación entre runtimes `hio_bench`.

1. Capa de contratos: `hio_trait` (protocolo de descomposición de buffers, topología de hardware, despertar entre núcleos y rasgos de driver ortogonales).
2. Capa base: `hio_slab` (listas enlazadas intrusivas y tabla de ranuras de micropáginas), `hio_buf` (descomposición de punteros crudos, buffers de fragmentos no atómicos, cinco niveles de memoria pool y combinadores de flujo genéricos), `hio_queue` (anillo de memoria compartida sin bloqueo entre procesos, tabla de ranuras con lock de secuencia y sincronización de espera por dirección).
3. Capa base POSIX: `hio_posix` (envoltura POSIX compartida entre los backends de Linux y macOS), `hio_linux_sys` (primitivas de sistema compartidas por los dos bucles de eventos de Linux), `hio_fsblock` (motor de archivos bloqueantes), `hio_reactor` (motor de preparación compartido por los dos bucles de eventos POSIX).
4. Capa de backends: `hio_uring` (anillo de `io_uring` sin envoltura), `hio_linux` (adaptación automática entre `io_uring` y `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend de pruebas de caos determinista en memoria pura `hio_mock` y backend bare-metal `hio_bare`.
5. Capa de planificación: `hio_exec` (bucle de eventos de un solo núcleo y pool de bloqueo con inicio perezoso), `hio_sync` (primitivas de sincronización en línea en pila, sin asignación en heap), `hio_mesh` (malla de canales entre núcleos con asignación perezosa bajo demanda), `hio_chan` (canales bloqueantes y asincrónicos sin bloqueo).
6. Capa de dominio: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` y `hio_req`.
7. Capa de fachada: `hio_macro` (macro procedimental de la biblioteca estándar pura, sin dependencias) y la fachada de ensamblaje estático de nivel superior `hio`.
8. Suite de evaluación: `hio_bench` (benchmarks de evaluación entre runtimes).

## Uso e interfaz

La división de tareas y la evolución de la arquitectura se pueden consultar en [issue](https://atomgit.com/net3/hio/tree/main/issue). El nombre del paquete del crate de fachada es `hio_runtime` y el nombre de la biblioteca es `hio`.

La fachada solo habilita `macro` por defecto; el ejemplo de un solo núcleo de abajo requiere activar la característica `req` (que implica implícitamente `tcp`, `dns`, `tls`, `fs`), y el ejemplo multi-núcleo requiere activar `tcp`.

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

Ejemplo de escucha simétrica multinúcleo (cero sobrecoste de colas inter-núcleo):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Vincula y reutiliza la dirección de escucha
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Recepción en ventana gestionada y reescritura sin copia de los datos originales
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
