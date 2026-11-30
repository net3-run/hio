# hio

Runtime assíncrono multiplataforma, com thread única por núcleo e baixo consumo de memória, projetado especificamente para mecanismos de armazenamento e transporte de rede por múltiplos caminhos.

Cada núcleo de execução mantém seu próprio laço de eventos e pool de memória privados, elimina operações atômicas e contenção de bloqueios no caminho crítico e devolve automaticamente ao sistema operacional a memória física ociosa depois que os picos de alta concorrência se dissipam.

## Recursos principais

- Agendamento uniconcore: cabeçalho de tarefa com contador deslocado de 56 bytes, anel de prontos fixo de 2 KB acoplado a uma lista encadeada de transbordo invasiva, roda de tempo hierárquica com bitmap de 4 KB; memória residente por núcleo inferior a 64 KB e zero instruções atômicas no caminho crítico.
- Recuperação elástica de páginas físicas: tabela de slots com bitmap de dois níveis para micropáginas de 4 KB, combinada com um limite inferior monotônico de geração para evitar falsos acertos; pools de buffers de cinco níveis alinhados a páginas devolvem automaticamente memória física conforme uma marca d'água deslizante; com cem mil conexões ociosas, a memória em espaço de usuário permanece abaixo de 13 MB.
- Driver nativo multiplataforma: no Linux, kernels modernos (5.1+) usam `io_uring` por padrão e mantêm o offload no kernel, com fallback automático para `epoll` em kernels antigos ou contêineres restritos; o backend pode ser especificado com `RuntimeBuilder::backend` / `Backend` ou `HIO_LINUX_BACKEND`, e o backend efetivo pode ser consultado com `Runtime::backend()`; o macOS adapta as classes de serviço aos núcleos de desempenho e eficiência e às dicas de bytes de eventos; o Windows integra sondagem de atividade com zero bytes e um anel de E/S sem threads. Cada plataforma é separada em pacotes independentes, com compilação isolada.
- Ajuste adaptativo à plataforma: durante a compilação, detecta o modo de baixo consumo, a cota de CPU do cgroup e os nós NUMA locais, passa automaticamente a usar espera por interrupções, evita threads de polling no kernel e aloca filas circulares no nó local; as threads bloqueantes têm sua prioridade reduzida conforme a plataforma (classe de serviço em segundo plano no macOS, EcoQoS no Windows e, no Linux, restrição ao conjunto de núcleos de eficiência energética), podendo essas configurações ser substituídas por `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` e `HIO_NO_NUMA_LOCAL`.
- Recursos em fatias ortogonais: infraestrutura de rede, transporte em fluxo, datagramas, soquetes de domínio local, leitura e gravação de arquivos, resolução de nomes de domínio, transporte criptografado e requisições de hipertexto são desacoplados entre si; os recursos são ativados conforme necessário e os módulos não habilitados não geram custo de compilação.
- Empréstimo puro de propriedade: toda a pilha se baseia em um modelo de cópia zero com empréstimo de propriedade e janelas gerenciadas; os fluxos criptografados adotam criptografia e descriptografia in loco, sem buffer duplo, e oferecem suporte a offload no kernel; o mecanismo de requisições usa chaves de site embutidas e varredura vetorial com largura de palavra.

## Avaliação de desempenho

Comparado com `tokio`, `smol`, `compio`, `monoio` e diversas bibliotecas de canais, filas e buffers de bytes em 11 máquinas reais, cobrindo Linux (x86_64, aarch64), macOS e Windows, com 100 cenários comparáveis no total.

Razão de aceleração média geométrica em relação ao melhor concorrente (valor acima de 1 indica que o hio é mais rápido):

| Plataforma | Nº de máquinas | Razão de aceleração |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Primitivas de sincronização, resolução de nomes de domínio, sinais, temporizadores e derivação de tarefas apresentam liderança clara; o eco de pequenos pacotes de rede e as tabelas de slots ainda ficam atrás. As diferenças e os itens de melhoria estão registrados em [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Resumo por categoria, comparação cenário a cenário e detalhes por máquina no [relatório de avaliação](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Estrutura de pacotes em camadas

O projeto contém 31 membros no workspace: as seis camadas e a camada de base POSIX somam 30 crates principais, além da suíte de avaliação entre runtimes `hio_bench`.

1. Camada de contratos: `hio_trait` (protocolo de decomposição de buffers, topologia de hardware, ativação entre núcleos e traits ortogonais de drivers).
2. Camada de infraestrutura: `hio_slab` (listas encadeadas intrusivas e tabelas de slots de micropáginas), `hio_buf` (decomposição por ponteiros brutos, buffers fatiados não atômicos, pools de memória de cinco níveis e combinadores genéricos de fluxos), `hio_queue` (anel de memória compartilhada sem locks entre processos, tabela de slots com seqlock e sincronização por espera em endereço).
3. Camada de base POSIX: `hio_posix` (encapsulamentos POSIX compartilhados pelos backends Linux e macOS), `hio_linux_sys` (primitivas de sistema compartilhadas pelos dois loops de eventos do Linux), `hio_fsblock` (motor de arquivos bloqueante), `hio_reactor` (motor de prontidão compartilhado pelos dois loops de eventos POSIX).
4. Camada de backends: `hio_uring` (conexão direta ao anel `io_uring`, sem camadas de encapsulamento), `hio_linux` (adaptação automática entre `io_uring` e `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, o backend de testes de caos determinísticos inteiramente em memória `hio_mock` e o backend bare metal `hio_bare`.
5. Camada de escalonamento: `hio_exec` (loop de eventos de núcleo único e pool de bloqueio com inicialização preguiçosa), `hio_sync` (primitivas de sincronização inline na pilha e sem alocações no heap), `hio_mesh` (malha de canais entre núcleos com alocação preguiçosa sob demanda), `hio_chan` (canais bloqueantes e assíncronos sem locks).
6. Camada de domínio: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` e `hio_req`.
7. Camada de fachada: `hio_macro` (macro procedural baseada exclusivamente na biblioteca padrão e sem dependências) e `hio`, a fachada de composição estática de nível superior.
8. Suíte de avaliação: `hio_bench` (avaliação de benchmarks entre runtimes).

## Uso e interfaces

A divisão de tarefas e a evolução da arquitetura estão em [issue](https://atomgit.com/net3/hio/tree/main/issue). O nome do pacote de fachada é `hio_runtime`, e o nome da biblioteca é `hio`.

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
