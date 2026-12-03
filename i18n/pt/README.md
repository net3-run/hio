# hio

Runtime assíncrono multiplataforma, com thread única por núcleo e baixo consumo de memória, projetado especificamente para mecanismos de armazenamento e transporte de rede por múltiplos caminhos.

Cada núcleo de execução mantém seu próprio laço de eventos e pool de memória privados, elimina operações atômicas e contenção de bloqueios no caminho crítico e devolve automaticamente ao sistema operacional a memória física ociosa depois que os picos de alta concorrência se dissipam.

## Avaliação de desempenho

Compilação nativa em 11 máquinas físicas, com comparação na mesma máquina contra `tokio`, `smol`, `compio`, `monoio` e diversas bibliotecas de canais, filas e buffers de bytes, abrangendo Linux (x86_64, aarch64), macOS e Windows, em um total de 103 cenários comparáveis. A média geométrica da aceleração em todos os cenários é de ×1,4 (valores acima de 1 indicam que o hio é mais rápido):

| Plataforma | Nº de hosts | Speedup médio geométrico |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Primitivas de sincronização (×6,6), resolução de nomes de domínio (×4,4), temporizadores (×3,8), sinais (×3) e geração de tarefas (×2,6) lideram; canais, rede e clientes de requisição já alcançaram a referência (×1); apenas a tabela de slots (×0,7) ainda está atrás. Os itens de melhoria estão registrados em [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Os resumos por categoria, a comparação cena a cena e o detalhamento por instância estão disponíveis no [relatório de avaliação](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Recursos principais

- Agendamento uniconcore: cabeçalho de tarefa com contador deslocado de 56 bytes, anel de prontos fixo de 2 KB acoplado a uma lista encadeada de transbordo invasiva, roda de tempo hierárquica com bitmap de 4 KB; memória residente por núcleo inferior a 64 KB e zero instruções atômicas no caminho crítico.
- Recuperação elástica de páginas físicas: a tabela de slots de bitmap em duas camadas para micropáginas de 4 KB, em conjunto com a discriminante nula do `PagedGenSlab` e o limite inferior de geração monótono para evitar falsos acertos; a pool de buffers alinhados por página em cinco faixas devolve automaticamente a memória física com base em marcas de água deslizantes. Em conjunto com o crate independente `hio_idle`, no Linux, 20.000 conexões TCP ociosas apresentam apenas 15 bytes de ocupação de heap por conexão (311,2 KiB de memória heap total; veja [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) e [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Driver nativo multiplataforma: no Linux, kernels modernos (5.1+) usam `io_uring` por padrão e mantêm o offload no kernel, com fallback automático para `epoll` em kernels antigos ou contêineres restritos; o backend pode ser especificado com `RuntimeBuilder::backend` / `Backend` ou `HIO_LINUX_BACKEND`, e o backend efetivo pode ser consultado com `Runtime::backend()`; o macOS adapta as classes de serviço aos núcleos de desempenho e eficiência e às dicas de bytes de eventos; o Windows integra sondagem de atividade com zero bytes e um anel de E/S sem threads. Cada plataforma é separada em pacotes independentes, com compilação isolada.
- Ajuste adaptativo à plataforma: durante a compilação, detecta o modo de baixo consumo, a cota de CPU do cgroup e os nós NUMA locais, passa automaticamente a usar espera por interrupções, evita threads de polling no kernel e aloca filas circulares no nó local; as threads bloqueantes têm sua prioridade reduzida conforme a plataforma (classe de serviço em segundo plano no macOS, EcoQoS no Windows e, no Linux, restrição ao conjunto de núcleos de eficiência energética), podendo essas configurações ser substituídas por `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` e `HIO_NO_NUMA_LOCAL`.
- Recursos em fatias ortogonais: infraestrutura de rede, transporte em fluxo, datagramas, soquetes de domínio local, leitura e gravação de arquivos, resolução de nomes de domínio, transporte criptografado e requisições de hipertexto são desacoplados entre si; os recursos são ativados conforme necessário e os módulos não habilitados não geram custo de compilação.
- Empréstimo puro de propriedade: toda a pilha se baseia em um modelo de cópia zero com empréstimo de propriedade e janelas gerenciadas; os fluxos criptografados adotam criptografia e descriptografia in loco, sem buffer duplo, e oferecem suporte a offload no kernel; o mecanismo de requisições usa chaves de site embutidas e varredura vetorial com largura de palavra.

## Estrutura de pacotes em camadas

O projeto inclui 33 membros de workspace: 30 crates principais distribuídos em sete grupos (contratos, fundação, base POSIX, backends, agendamento, domínio e fachada), além da suíte de avaliação entre runtimes `hio_bench`, do benchmark de comparação de memória ociosa independente `hio_bench_mem` e do pacote de adaptação Ctrl+C `hio_ctrl_c`.

1. Camada de contratos: `hio_trait` (protocolo de decomposição de buffers, topologia de hardware, ativação entre núcleos e traits ortogonais de drivers).
2. Camada de infraestrutura: `hio_slab` (listas encadeadas intrusivas e tabelas de slots de micropáginas), `hio_buf` (decomposição por ponteiros brutos, buffers fatiados não atômicos, pools de memória de cinco níveis e combinadores genéricos de fluxos), `hio_queue` (anel de memória compartilhada sem locks entre processos, tabela de slots com seqlock e sincronização por espera em endereço).
3. Camada de base POSIX: `hio_posix` (abstração POSIX compartilhada pelos backends de Linux e macOS), `hio_linux_sys` (primitivas de sistema compartilhadas pelos dois loops de eventos do Linux), `hio_fsblock` (motor de arquivos bloqueante, que gera o encaminhamento do driver de arquivos com `fs_driver_impl!`), `hio_reactor` (motor de prontidão compartilhado pelos dois loops de eventos POSIX, que gera o encaminhamento dos drivers de soquetes com `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` e `uds_driver_impl!`).
4. Camada de backends: `hio_uring` (acesso direto ao anel `io_uring`, sem wrappers, com waiters multi-shot compartilhando a máquina de estados `multishot`), `hio_linux` (adaptação automática entre `io_uring` e `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, o backend `hio_mock` de testes de caos determinísticos exclusivamente em memória e o backend bare-metal `hio_bare`. Os drivers de soquetes e arquivos de `hio_epoll` e `hio_mac` são gerados por macros da camada de base, restando apenas os loops de eventos, os handles públicos e as chamadas de sistema da plataforma.
5. Camada de escalonamento: `hio_exec` (loop de eventos de núcleo único e pool de bloqueio com inicialização preguiçosa), `hio_sync` (primitivas de sincronização inline na pilha e sem alocações no heap), `hio_mesh` (malha de canais entre núcleos com alocação preguiçosa sob demanda), `hio_chan` (canais bloqueantes e assíncronos sem locks).
6. Camada de domínio: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` e `hio_req`.
7. Camada de fachada: `hio_macro` (macro procedural de dependência zero, exclusivamente com a biblioteca padrão) e a fachada de montagem estática de nível superior `hio` (nome de pacote e nome de biblioteca ambos `hio`; símbolos de ajuste interno e fiação encapsulados com `#[doc(hidden)]`; o recurso `idle-poll` mantido apenas nesta camada de fachada).
8. Camada de adaptação: `hio_ctrl_c` (trava de polling `Ctrl+C` acima da fachada, dependente da característica `signal` de `hio`).
9. Suíte de avaliação: `hio_bench` (benchmarks de desempenho entre runtimes) e `hio_bench_mem` (prova de memória de conexões ociosas em processo isolado).

## Uso e interfaces

Para a divisão de tarefas e a evolução da arquitetura, consulte [issue](https://atomgit.com/net3/hio/tree/main/issue). O nome do pacote de fachada é `hio`, e o nome da biblioteca é `hio`.

A fachada habilita apenas `macro` por padrão; o exemplo de núcleo único abaixo requer a feature `req` (que traz implicitamente `tcp`, `dns`, `tls`, `fs`), e o exemplo multinúcleo requer `tcp`.

Exemplo minimalista de execução em núcleo único:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Cria o cliente e dispara uma requisição HTTPS, lendo o corpo completo da resposta
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Novo Endpoint de API

A fachada `hio::tcp` adiciona funções convenientes baseadas no núcleo atual, dispensando a criação manual de `NetCore`:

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

- `listen` / `listen_reused`: vincula endereços de escuta ao núcleo de runtime atual; o segundo habilita a reutilização de endereço.
- `connect`: conecta a um endereço numérico.
- `connect_host`: conexão direta com literais IP; nomes de domínio são resolvidos com A/AAAA intercalados e cada endereço participa de uma corrida escalonada — uma família inválida ou endereço inativo custa apenas uma fração de RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: obtém o resolver por thread do núcleo atual.

Dois novos interfaces no lado de buffer e arquivo:

- `hio::buf::ReadRentExt::append(buf)`: lê diretamente na capacidade remanescente do `Vec` e estende o comprimento; se a capacidade livre for zero, retorna `Ok(0)` sem alocar intermediários.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: a escrita posicionada passa a usar um receptor compartilhado; o backend envia com deslocamento explícito, permitindo que escritas em intervalos não sobrepostos avancem simultaneamente.

Para o polling de `Ctrl+C` / `SIGTERM`, consulte o crate independente [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Exemplo de escuta simétrica multinúcleo (sem overhead de filas entre núcleos):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Associa e reutiliza o endereço de escuta
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Recebe pela janela gerenciada e então grava de volta exatamente como está, com cópia zero
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
