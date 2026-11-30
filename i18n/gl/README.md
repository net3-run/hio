# hio

Runtime asíncrono de baixo consumo de memoria, un fío por núcleo, multiplataforma, deseñado especificamente para motores de almacenamento e transmisión de rede multipuxo.

Cada núcleo de execución xera un bucle de eventos e unha pousa de memoria privados; a ruta quente elimina operacións atómicas e contención de candados, e tras o decaemento dos picos de alta concorrencia devolve automaticamente a memoria física ociosa ao sistema operativo.

## Características principais

- Agendamento monocore: cabeceira de tarefa con contaxe por desprazamento de 56 bytes, aro de listo fixo de 2 KB en parella cunha lista ligada intrusiva de desbordamento, roda de tempo xerárquica con mapa de bits de 4 KB, memoria residente monocore inferior a 64 KB, cero instrucións atómicas na traxectoria quente.
- Recuperación elástica de páxinas físicas: táboa de slot de dous niveis de mapa de bits para micropáxinas de 4 KB cun límite inferior de xeración monotónica para evitar falsos acertos; cinco niveis de pousa de memoria axeitados á páxina que devolven automaticamente a memoria física segundo un nivel de auga deslizante; memoria en espazo de usuario para cen mil conexións ociosas inferior a 13 MB.
- Controlador nativo para todas as plataformas: Linux nos núcleos modernos (5.1+) usa `io_uring` por defeito e preserva a descarga ao núcleo; nos núcleos antigos ou contedores restrinxidos, retrocede automaticamente a `epoll`. Pódese especificar mediante `RuntimeBuilder::backend` / `Backend` ou `HIO_LINUX_BACKEND` e consultar o backend real vía `Runtime::backend()`; macOS adapta os niveis de servizo dos núcleos grandes e pequenos e os indicios de bytes de eventos; Windows fusiona a probe de vivencia de cero bytes coas aneis de entrada/saída sen fíos. Cada plataforma ten un empaquetado independente que illa a compilación.
- Axuste autoadaptativo por plataforma: en tempo de compilación detecta baixo consumo, cota de CPU de cgroup e nodo local NUMA; cambia automaticamente a espera por interrupción, evita os fíos de sondeo do núcleo e asigna as filas circulares no nodo local; os fíos bloqueantes degradan segundo a plataforma (nivel de servizo de segundo plano en macOS, EcoQoS en Windows, limitado ao conxunto de núcleos de eficiencia enerxética en Linux), e pódese sobrescribir mediante `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` ou `HIO_NO_NUMA_LOCAL`.
- Rexións de capacidade ortogonais: base de rede, transmisión en fluxo, datagramas, soquetes de dominio local, lectura e escritura de ficheiros, resolución de nomes de dominio, transmisión cifrada e solicitudes de hipertexto, todas desacopladas entre si; activación de características baixo demanda e cero custo de compilación para módulos non habilitados.
- Cesión de propiedade pura: todo o conxunto baséase nun modelo de cesión de propiedade e fiestra xestionada sen copia; os fluxos cifrados empregan cifrado e descifrado in situ sen dobre pousa e con soporte de descarga ao núcleo; o motor de solicitudes utiliza chaves de sitio inline e escaneamento vectorial a ancho de palabra.

## Avaliación de rendemento

Comparación con `tokio`, `smol`, `compio`, `monoio` e varias bibliotecas de canles, colas e búfers de bytes, en 11 máquinas físicas reais na mesma máquina, cubrindo Linux (x86_64, aarch64), macOS e Windows, con 100 escenarios comparables en total.

Factor de aceleração media xeométrica respecto ao mellor competidor (un valor maior de 1 indica que hio é máis rápido):

| Plataforma | Nº de máquinas | Factor de aceleração |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Os primitivos de sincronización, a resolución de nomes de dominio, os sinais, os temporizadores e o derivado de tarefas son claramente superiores; o eco de pequenos paquetes de rede e a táboa de fendas aínda van por detrás. A diferenza e os melloramentos están documentados en [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). O resumo por categorías, a comparación caso a caso e o detalle por máquina están no [informe de avaliación](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Estrutura de paquetes en capas

O proxecto inclúe 31 membros do espazo de traballo: 30 crates de núcleo nas seis capas e na capa base POSIX, ademais da suite de avaliación entre tempos de execución `hio_bench`.

1. Capa de contrato: `hio_trait` (protocolo de descomposición de búferes, topoloxía de hardware, despertado entre núcleos e trazos de controladores ortogonais).
2. Capa de base: `hio_slab` (listas ligadas intrusivas e táboas de slots de micro-páxinas), `hio_buf` (descomposición de punteiros nus, búferes de rebanas non atómicas, cinco niveis de pocha de memoria e combinadores xerais de fluxos), `hio_queue` (aneis de memoria compartida sen bloqueo entre procesos, táboas de slots con bloqueo por secuencia e sincronización de espera por enderezo).
3. Capa base POSIX: `hio_posix` (encapsulación POSIX compartida polos backends de Linux e macOS), `hio_linux_sys` (primitivas de sistema compartidas polos dous bucles de eventos de Linux), `hio_fsblock` (motor de ficheiros bloqueantes), `hio_reactor` (motor de pronto compartido polos dous bucles de eventos POSIX).
4. Capa de backends: `hio_uring` (conexión directa a aneis de `io_uring` sen encapsulación), `hio_linux` (adaptación automática entre `io_uring` e `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, o backend de probas de caos determinístico en memoria pura `hio_mock` e o backend a nivel de metal `hio_bare`.
5. Capa de planificación: `hio_exec` (bucle de eventos dun único núcleo e piscina de fíos bloqueantes con arranque diferido), `hio_sync` (primitivas de sincronización enliñadas na pila sen asignación en memoria dinámica), `hio_mesh` (grella de canles entre núcleos con asignación diferida baixo demanda), `hio_chan` (canles bloqueantes e asíncronas sen bloqueo).
6. Capa de dominio: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` e `hio_req`.
7. Capa de fachada: `hio_macro` (macros procedimentais de biblioteca estándar pura sen dependencias) e a fachada de ensamblaxe estática de nivel superior `hio`.
8. Suite de avaliación: `hio_bench` (avaliación de referencia entre tempos de execución).

## Uso e interfaces

A división de tarefas e a evolución da arquitectura pódense consultar en [issue](https://atomgit.com/net3/hio/tree/main/issue). O nome do paquete de fachada é `hio` e o nome da biblioteca é `hio`.

A fachada só activa `macro` por defecto; o exemplo de un único nucleo de abaixo require activar a característica `req` (que trae implícita `tcp`, `dns`, `tls`, `fs`), e o exemplo multi-nucleo require activar `tcp`.

Exemplo mínimo de execución dun só núcleo:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Crea un cliente e inicia unha solicitude HTTPS; lée o corpo completo da resposta
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Exemplo de escoita simétrica multinúcleo (cero sobrecarga de cola entre núcleos):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Liga e reusa a dirección de escucha
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Receptación na xanela xestionada; despois, reescritura orixinal sen copia
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
