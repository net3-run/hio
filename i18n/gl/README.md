# hio

Runtime asíncrono de baixo consumo de memoria, un fío por núcleo, multiplataforma, deseñado especificamente para motores de almacenamento e transmisión de rede multipuxo.

Cada núcleo de execución xera un bucle de eventos e unha pousa de memoria privados; a ruta quente elimina operacións atómicas e contención de candados, e tras o decaemento dos picos de alta concorrencia devolve automaticamente a memoria física ociosa ao sistema operativo.

## Avaliación de rendemento

Compilación nativa en 11 máquinas reais, comparadas na mesma máquina con `tokio`, `smol`, `compio`, `monoio` e con varias bibliotecas de canles, colas e búfers de bytes, cubrindo Linux (x86_64, aarch64), macOS e Windows, con un total de 103 escenarios comparables. A taxa de aceleración media xeométrica para todos os escenarios é de ×1,4 (un valor superior a 1 indica que hio é máis rápido):

| Plataforma | Nº de máquinas | Razón de aceleración media xeométrica |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

As primitivas de sincronización (×6.6), a resolución de nomes de dominio (×4.4), os temporizadores (×3.8), os sinais (×3) e o lanzamento de tarefas (×2.6) van á fronte; as canles, a rede e o cliente de peticións xa igualan a referencia (×1), e só a táboa de ranuras (×0.7) aínda queda atrás. Os puntos de mellora están rexistrados en [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). O resumo por categorías, a comparación escenario por escenario e o desglose por máquina poden consultarse no [informe de avaliación](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Características principais

- Agendamento monocore: cabeceira de tarefa con contaxe por desprazamento de 56 bytes, aro de listo fixo de 2 KB en parella cunha lista ligada intrusiva de desbordamento, roda de tempo xerárquica con mapa de bits de 4 KB, memoria residente monocore inferior a 64 KB, cero instrucións atómicas na traxectoria quente.
- Recuperación elástica de páxinas físicas: a táboa de ranuras de bitmap de dous niveis para micropáxinas de 4 KB, xunto ao `PagedGenSlab` de discriminante cero e á cota inferior xeracional monotónica para prevenir acertos falsos; un pool de búferes aliñados por páxina de cinco niveis devolve automaticamente a memoria física segundo un nivel de auga deslizante; xunto co crate independente `hio_idle`, en Linux 20.000 conexións TCP ociosas ocupan só 15 bytes de heap por conexión (311,2 KiB de memoria total de heap; ver en detalle [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) e [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Controlador nativo para todas as plataformas: Linux nos núcleos modernos (5.1+) usa `io_uring` por defeito e preserva a descarga ao núcleo; nos núcleos antigos ou contedores restrinxidos, retrocede automaticamente a `epoll`. Pódese especificar mediante `RuntimeBuilder::backend` / `Backend` ou `HIO_LINUX_BACKEND` e consultar o backend real vía `Runtime::backend()`; macOS adapta os niveis de servizo dos núcleos grandes e pequenos e os indicios de bytes de eventos; Windows fusiona a probe de vivencia de cero bytes coas aneis de entrada/saída sen fíos. Cada plataforma ten un empaquetado independente que illa a compilación.
- Axuste autoadaptativo por plataforma: en tempo de compilación detecta baixo consumo, cota de CPU de cgroup e nodo local NUMA; cambia automaticamente a espera por interrupción, evita os fíos de sondeo do núcleo e asigna as filas circulares no nodo local; os fíos bloqueantes degradan segundo a plataforma (nivel de servizo de segundo plano en macOS, EcoQoS en Windows, limitado ao conxunto de núcleos de eficiencia enerxética en Linux), e pódese sobrescribir mediante `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` ou `HIO_NO_NUMA_LOCAL`.
- Rexións de capacidade ortogonais: base de rede, transmisión en fluxo, datagramas, soquetes de dominio local, lectura e escritura de ficheiros, resolución de nomes de dominio, transmisión cifrada e solicitudes de hipertexto, todas desacopladas entre si; activación de características baixo demanda e cero custo de compilación para módulos non habilitados.
- Cesión de propiedade pura: todo o conxunto baséase nun modelo de cesión de propiedade e fiestra xestionada sen copia; os fluxos cifrados empregan cifrado e descifrado in situ sen dobre pousa e con soporte de descarga ao núcleo; o motor de solicitudes utiliza chaves de sitio inline e escaneamento vectorial a ancho de palabra.

## Estrutura de paquetes en capas

O proxecto inclúe 33 membros no espazo de traballo: 30 crates centrais repartidas en sete grupos (contrato, base, base POSIX, backend, programación, dominio e fachada), máis a suite de avaliación entre runtimes `hio_bench`, a referencia independente de comparación de memoria ociosa `hio_bench_mem` e o paquete adaptador de Ctrl+C `hio_ctrl_c`.

1. Capa de contrato: `hio_trait` (protocolo de descomposición de búferes, topoloxía de hardware, despertado entre núcleos e trazos de controladores ortogonais).
2. Capa de base: `hio_slab` (listas ligadas intrusivas e táboas de slots de micro-páxinas), `hio_buf` (descomposición de punteiros nus, búferes de rebanas non atómicas, cinco niveis de pocha de memoria e combinadores xerais de fluxos), `hio_queue` (aneis de memoria compartida sen bloqueo entre procesos, táboas de slots con bloqueo por secuencia e sincronización de espera por enderezo).
3. Capa base POSIX: `hio_posix` (envoltura POSIX compartida polos back-ends de Linux e macOS), `hio_linux_sys` (primitivas de sistema compartidas polos dous bucles de eventos de Linux), `hio_fsblock` (motor de ficheiros bloqueante que xera o reenvío do conductor de ficheiros mediante `fs_driver_impl!`), `hio_reactor` (motor de listaxe compartido polos dous bucles de eventos POSIX, que xera o reenvío dos condutores de sockets mediante `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` e `uds_driver_impl!`).
4. Capa de back-ends: `hio_uring` (conexión directa á `io_uring` sen envoltura; o agardador multi-shot comparte a máquina de estados `multishot`), `hio_linux` (adaptación automática entre `io_uring` e `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, o back-end de probas de caos determinista en memoria pura `hio_mock` e o back-end bare-metal `hio_bare`. Os condutores de sockets e ficheiros de `hio_epoll` e `hio_mac` son xerados polas macros da capa base; só se conservan o bucle de eventos, as manipulacións públicas e as chamadas de sistema da plataforma.
5. Capa de planificación: `hio_exec` (bucle de eventos dun único núcleo e piscina de fíos bloqueantes con arranque diferido), `hio_sync` (primitivas de sincronización enliñadas na pila sen asignación en memoria dinámica), `hio_mesh` (grella de canles entre núcleos con asignación diferida baixo demanda), `hio_chan` (canles bloqueantes e asíncronas sen bloqueo).
6. Camada de dominio: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` e `hio_req`.
7. Camada de fachada: `hio_macro` (macro procedimental de cero dependencias, só biblioteca estándar pura) e a fachada estática de montaxe de nivel superior `hio` (o nome do paquete e o nome da biblioteca son ambos `hio`; os símbolos internos de axuste e enganche quedan encerrados en `#[doc(hidden)]`, e a característica `idle-poll` só se conserva nesta camada de fachada).
8. Capa de adaptación: `hio_ctrl_c` (pestillo de sondeo de `Ctrl+C` por riba da fachada, depende da característica `signal` de `hio`).
9. Suite de avaliación: `hio_bench` (referencia de rendemento entre runtimes) e `hio_bench_mem` (proba de memoria de conexións ociosas en proceso illado).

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

### Novas interfas

A fachada `hio::tcp` engade funcións de conveniencia baseadas no actual tempo de execución, eliminando a necesidade de crear `NetCore` manualmente:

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

- `listen` / `listen_reused`: vincula un enderezo de escoita no actual tempo de execución; a segunda opción activa a reutilización de enderezos.
- `connect`: conecta cun enderezo numérico.
- `connect_host`: conexión directa con literais IP; os nomes de dominio resólvense con A/AAAA de forma alternada e cada enderezo compite cunha escala de tempos, unha familia defectuosa ou un enderezo inactivo só custa unha fracción dun RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: obtén o resoltor interno de fío do actual tempo de execución.

Engádanse dúas novas interfaces no lado do búfer e dos ficheiros:

- `hio::buf::ReadRentExt::append(buf)`: le directamente na capacidade restante de `Vec` e estende a lonxitude; se a capacidade libre é cero, devolve `Ok(0)` sen producir aloxamentos intermedios.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: a escritura posicionada cambia a receptor compartido; o backend presenta segundo un desprazamento explícito, e varias escrituras a intervalos disxuntos poden estar en curso á vez.

O sondeo de `Ctrl+C` / `SIGTERM` vese no crate autónomo [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
