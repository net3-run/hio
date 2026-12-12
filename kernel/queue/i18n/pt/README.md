# hio_queue

Componente de filas sem bloqueio e memória compartilhada entre processos do runtime do hio. Oferece anéis de capacidade finita, handoff de capacidade 1, filas segmentadas ilimitadas, listas encadeadas intrusivas, além de anéis e slabs paginadas sobre mapeamentos de memória compartilhada. O lado de despertar oferece flags de três estados, backoff topologicamente consciente, espera de endereço intra-processo e drivers de futex e wait-on-address entre processos.

As filas utilizam apenas operações atômicas e chamadas de sistema da plataforma, sem manter locks globais. Os anéis, filas de slot único e filas segmentadas intra-processo são unificados sob a interface `RawQueue`; seletores e lógica de espera não precisam distinguir tipos específicos de fila.

## Avaliação de desempenho

${ ./bench.md }

## Características principais

- Isolamento de linha de cache: o `CachePad` alinha à linha de cache da arquitetura de destino (x86_64, aarch64, arm64ec, powerpc64: 128 bytes), com cursores de produtor e consumidor em linhas distintas, evitando falsa partilha.
- Anéis de capacidade finita: os arrays de slots de `SpscRing`, `MpscRing` e `MpmcRing` são dimensionados pela capacidade lógica; os tickets pulam posições de cauda não utilizadas a cada volta; o produtor não lê o cursor do consumidor no caminho rápido. `SpscRing` e `LazySpscRing` suportam push e pop em lote; `MpscRing` suporta pop em lote. `LazySpscRing` não aloca memória de slots antes da primeira escrita.
- Handoff de slot único: `OneSpsc` usa um slot e uma palavra de estado atômica; `OneMpsc` e `OneMpmc` usam dois slots e tickets. A capacidade lógica é fixa em 1, com armazenamento inline e sem alocação de memória na heap.
- Filas segmentadas: `SpscSeg`, `MpscSeg` e `MpmcSeg` têm capacidade ilimitada. Os blocos SPSC e MPSC são de 128 slots; os blocos MPMC são de 63 slots. Blocos totalmente lidos entram no pool de reserva; em estado estável, o alocador não é chamado repetidamente. Cada slot MPMC tem estados `WRITE`, `READ` e `DESTROY`; o último leitor reutiliza o bloco inteiro. O produtor reivindica o ticket por CAS; o produtor do último slot disponível instala o bloco sucessor antes de gravar o valor; o consumidor só retira slots já publicados, portanto um produtor lento procurando um bloco não salta sobre blocos já reutilizados. A MPMC ilimitada oferece ainda `MpmcShardSeg` com faixas por thread de produtor: 16 faixas independentes `MpmcSeg`, cada uma mantendo o protocolo completo de reutilização; produtores e consumidores não disputam mais a mesma linha de tickets. O consumidor varre apenas as faixas usadas, conforme o mapa de bits `used`. As faixas shard são instaladas sob demanda, cada uma cacheando apenas 1 / 2 blocos de reserva. `MpscShardSeg` / `MpmcShardSeg` em faixa vazia ocupa ~1,2 KB / 0,9 KB (payload `u64`); `SegFifo` de faixa única ocupa ~2,0 KB / 1,4 KB. Faixas não usadas não alocam blocos de mensagem; cada faixa usada só aloca a carcaça da faixa e o primeiro bloco no primeiro envio (para `u64`: carcaça de 512 bytes, bloco de 2072 / 1024 bytes).
- MPSC intrusiva: `IntrusiveMpsc` incorpora o `MpscNode` ao objeto de negócio; enfileirar é um `swap` único; desenfileirar retorna `PopRes::Item`, `PopRes::Empty` ou `PopRes::Busy`; `drain_batch` processa nós em lote.
- Flags de despertar: `AwakeFlag` mantém os três estados `IDLE`, `NOTIFIED` e `AWAKE`. `mark_notified` retorna diretamente quando o alvo já está desperto; ao detectar um despertar de outro ainda em trânsito, aguarda a consolidação da reivindicação; se a reivindicação for revogada, reivindica novamente e inicia a chamada de sistema. `reset_to_idle` retorna o despertar em competição com o sono, evitando perda de despertar.
- Portal de sono unificado: `SleepGate` agrupa o estado de controle, o preenchimento de linha de cache e o par `light_barrier` / `heavy_barrier` num único ponto, compartilhado por seletor, núcleo do runtime e loop de UI. Os estados são `IDLE`, `ARMED`, `PENDING` e `SIGNALED`: após a reivindicação, o estado fica primeiro em `PENDING`; só passa a `SIGNALED` se o despertar for bem-sucedido; em falha, retrocede para `ARMED`. Assim, a parte que avistar uma reivindicação em trânsito aguardará sua consolidação, em vez de tratar um despertar não entregue como notificado. `AwakeFlag` revoga o bit `NOTIFIED` em caso de falha de despertar, para que a repetição não seja bloqueada pela própria marca anterior.
- Handoff de uso único: `oneshot` publica o valor e o despertar com uma única `fetch_or`; o receptor retira com uma única leitura. Suporta bloqueio, assíncrono, tempo limite e cancelamento.
- Backoff e park: `Backoff` e `BackoffCfg` avançam em duas etapas de orçamento — giro e cessão —; os valores padrão são selecionados por arquitetura e número de CPUs disponíveis; `set_cfg` pode sobrescrever a configuração global. O módulo `park` oferece `wait`, `wait_timeout`, `wake_one`, `wake_all` intra-processo, além de `Doorbell` com barreira assimétrica pareada.
- Interface de fila bruta: `RawQueue` unifica push, pop e consulta de comprimento e capacidade; `RawSelectQueue` usa `try_select` para obter o token e `read_token` para mover o elemento; a implementação MPMC reserva o slot na fase de select.
- A impressão digital do layout do cabeçalho de memória compartilhada é calculada por FNV-1a local; anéis e slabs compartilhados não utilizam biblioteca de hash. `ihash` é usado apenas no cache da tabela de espera de semáforos nomeados no Windows.
- Espera inter-processo: `OsSharedPark` implementa o `SharedPark` do [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs); macOS usa `os_sync_wait_on_address`; Linux usa `FUTEX_WAIT_BITSET` com prazo de relógio monótono. `ShmParkTable` e `ShmParkCtx` colocam a tabela de contagem de espera no mapeamento compartilhado e convertem offsets pelo endereço base do mapeamento.
- Anéis e slabs de memória compartilhada: `ShmSpscRing` e `ShmMpscRing` representam ponteiros internos como deslocamentos em bytes relativos ao endereço base do mapeamento, permitindo anexação em endereços virtuais distintos entre processos. `ShmPagedSlab` fornece leitura de snapshot com páginas fixas, mapa de bits e seqlock de geração.

## Controle por recurso

| Nome do recurso    | Habilita também                          | Capacidades adicionais                                                                                                             |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm`                      | Habilita simultaneamente os dois itens abaixo                                                                                                     |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (somente Windows) | Espera de endereço intra-processo e doorbell (`park`, `Doorbell`, `OsSharedPark`), handoff de uso único `Oneshot`, conversão de `ShmError` para `std::io::Error`, e detecção de configuração de backoff pelo número de CPUs; a tabela de espera de semáforos nomeados para alvos Windows usa `ihash` |
| `shm`     | Introduz `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` e constantes `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Ao desabilitar `std` (`--no-default-features`), o pacote inteiro é compilado com `#![no_std]` + `alloc`: anéis intra-processo, filas de slot único, filas segmentadas, MPSC intrusiva, `Backoff`, `AwakeFlag` e `ShmParkTable`/`ShmParkCtx` continuam disponíveis; a fase de cessão do backoff degenera para `core::hint::spin_loop()`; as barreiras usam `fence` de hardware puro. `park`, `Doorbell`, `OsSharedPark` e a conversão para `std::io::Error` são removidos. Ao desabilitar também `shm`, anéis de memória compartilhada, slab de memória compartilhada, `ShmError` e a dependência de `thiserror` são removidos; nesse caso, a árvore de dependências não contém `std`, `libc` nem `windows-sys`.

## Layout de arquivos

Apenas implementações referenciadas externamente por caminho mantêm `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); os demais módulos são privados; itens públicos são exportados de forma plana a partir da raiz do crate.

- `src/lib.rs`: declarações de módulos, controle de recursos e exportações públicas.
- `src/raw.rs`: traits `RawQueue` e `RawSelectQueue`.
- `src/pad.rs`: wrapper de alinhamento de linha de cache `CachePad`.
- `src/lap.rs`: aritmética de tickets e mapeamento de slots dos anéis de capacidade finita.
- `src/spsc_ring.rs`: anel SPSC de capacidade finita e variante de alocação preguiçosa.
- `src/mpsc_ring.rs`: anel MPSC de capacidade finita.
- `src/mpmc_ring.rs`: anel MPMC de capacidade finita.
- `src/one.rs`: filas SPSC, MPSC e MPMC de capacidade 1.
- `src/seg_spsc.rs`: fila segmentada SPSC ilimitada.
- `src/seg_mpsc.rs`: fila segmentada MPSC ilimitada, cadeia de ticket única, FIFO global entre produtores.
- `src/seg_shard.rs`: mecanismo de faixas compartilhado pelas filas segmentadas MPSC e MPMC: cache de faixas por thread, tabela de instalação preguiçosa de 16 slots, contenda na primeira instalação, reutilização de blocos de reserva, varredura por mapa de bits e destruição (recurso `std`).
- `src/seg_mpsc_shard.rs`: variante por thread de produtor para MPSC ilimitada, 16 faixas independentes `MpscSeg`, FIFO na mesma thread, não ordenado entre threads (recurso `std`).
- `src/seg_mpmc.rs`: fila segmentada MPMC ilimitada, cadeia de ticket única, FIFO global entre produtores.
- `src/seg_mpmc_shard.rs`: variante por thread de produtor para MPMC ilimitada, 16 faixas independentes `MpmcSeg`; o consumidor varre todas as faixas; FIFO na mesma thread, não ordenado entre threads (recurso `std`).
- `src/intrusive.rs`: fila e nó MPSC intrusivos.
- `src/awake.rs`: flag de despertar de três estados.
- `src/sleep_gate.rs`: portal de sono `SleepGate`, incluindo o estado de reivindicação em trânsito `PENDING`.
- `src/oneshot.rs`: handoff de valor único de uso único `OneshotTx`, `OneshotRx` e `oneshot` (recurso `std`).
- `src/backoff.rs`: backoff de giro e cessão.
- `src/park.rs`: espera de endereço, despertar e doorbell intra-processo (recurso `std`).
- `src/barrier.rs`: barreiras de memória na fronteira de despertar. `light_barrier` / `heavy_barrier` formam um par assimétrico (no Linux, ao registrar `membarrier` expedited, o caminho quente tem zero cercas de hardware; no Windows, usa `compiler_fence` + `FlushProcessWriteBuffers` no caminho frio). `sc_fence` é a cerca rígida única do protocolo SC simétrico. `light_barrier_free` informa se a metade leve do protocolo assimétrico local está isenta de cerca de hardware (o chamador escolhe entre os dois protocolos com base nisso).
- `src/park_shared.rs`: driver de `SharedPark` inter-processo (recurso `std`) e tabela de espera compartilhada disponível sem `std`.
- `src/shm_ring.rs`: anéis SPSC e MPSC de memória compartilhada (recurso `shm`).
- `src/shm_slab.rs`: slab paginada de memória compartilhada (recurso `shm`).
- `src/error.rs`: `ShmError` (recurso `shm`).

## Uso e interfaces

Os anéis, filas de slot único e filas segmentadas intra-processo implementam `hio_queue::RawQueue`. Após importar a trait, utilize `try_push` e `try_pop`. `LazySpscRing` implementa apenas `RawQueue`; os demais anéis de capacidade finita, filas de slot único e filas segmentadas implementam também `RawSelectQueue`, para que o seletor faça a coleta em duas fases.

### Anéis de capacidade finita

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` e `MpmcRing::new(cap)` criam filas com capacidade lógica `cap`.

`SpscRing` e `LazySpscRing` oferecem `push_batch` e `pop_batch`; `MpscRing` oferece `pop_batch`. `LazySpscRing` não aloca o array de slots antes da primeira escrita; `is_allocated` reporta esse estado.

`MpscRing` e `MpmcRing` publicam elementos com carimbo de slot `Release` e par de barreiras assimétricas (barreira leve no produtor, pesada no lado em espera), em pareamento com a sondagem de fila vazia do seletor. O lado de consumo de `MpscRing` só grava seu próprio campo cacheado, sem CAS.

### Handoff de slot único e filas segmentadas

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` e `OneMpmc::new()` não recebem capacidade; a capacidade lógica é fixa em 1, com estado e slot inline na estrutura.

`SpscSeg::new()`, `MpscSeg::new()` e `MpmcSeg::new()` criam filas ilimitadas. `push` não retorna falha; `trim_spare` libera blocos do pool de reserva e retorna a quantidade. Os números de blocos de reserva para as três classes de fila são, respectivamente, 1, 8 e 4.

### Filas intrusivas

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node é exclusivo e o endereço permanece válido até a remoção da fila
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` aloca na heap um nó stub. `push` encadeia o nó com um `swap` único; `try_pop` retorna `PopRes::Busy` enquanto o produtor não terminou o encadeamento; `drain_batch(limit, on_item)` faz giro sobre `Busy` e, sob a restrição de consumidor único, desenfileira em lote e retorna a quantidade.

### Despertar, backoff e park

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Lado do envio: retorna true quando o alvo já está desperto, sem chamada de sistema; se um despertar em trânsito não estiver consolidado, inicia a própria chamada de sistema
let already_awake = flag.mark_notified();
// Loop do alvo: publica IDLE e retorna se há um despertar em competição
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` de `AwakeFlag` retorna o estado `AWAKE`; `set_awake` limpa a notificação pendente; `reset_to_idle` publica `IDLE` antes do sono. `mark_notified` registra o despertar e informa se esta chamada precisa de sistema: retorna verdadeiro quando o alvo está desperto; apenas o bit `NOTIFIED` indica que a chamada de outro remetente ainda está em trânsito — faz giro limitado com cessão até consolidar; se o alvo passar a `AWAKE`, considera-se entregue; se a reivindicação for revogada, reivindica novamente e retorna falso, cabendo ao chamador iniciar a chamada de sistema.

`BackoffCfg::new(spin_limit, yield_limit)` especifica o orçamento; `Backoff::new` usa a configuração global atual; `with_cfg` usa uma configuração explícita; `with_profile` recebe a profundidade de giro e cessão derivada de `HardwareProfile`; `for_selector_wait` é usado para espera bloqueante do seletor. `spin`, `snooze` e `yield_now` avançam a sequência; `is_done` reporta esgotamento do orçamento; `reset` recomeça. `set_cfg` sobrescreve a configuração em nível de processo; `active_cfg` retorna a configuração vigente.

No módulo `hio_queue::park`, `wait`, `wait_timeout`, `wake_one` e `wake_all` operam sobre `AtomicU32`. `Doorbell` oferece `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` e `park_until`.

### Interface de fila bruta

`RawQueue` define `Item` e `IS_BOUNDED` e fornece os seguintes métodos:

- `unsafe try_push_ptr`: move um elemento a partir de um ponteiro; em sucesso, a propriedade é transferida à fila.
- `try_push`, `try_push_one`: push por valor; em falha, retorna o valor original. `try_push_one` só sonda uma vez: anel cheio falha imediatamente, sem executar o giro de tolerância de anel cheio que bloqueia o remetente; assim, envio assíncrono e `try_send` gerenciam o próprio orçamento de repetição.
- `try_pop`, `try_pop_final`, `try_pop_cached`: pop de elemento; os dois últimos servem para reconfirmação nos caminhos de espera e seleção.
- `len`, `cap`, `is_empty`, `is_full`: consulta de comprimento e capacidade; em filas ilimitadas, `cap` retorna `None`.

`RawSelectQueue` adiciona `Token` e `CLAIM_ON_SELECT` e oferece:

- `try_select`: tenta selecionar o próximo elemento legível e retorna o token; quando `CLAIM_ON_SELECT` é true, reserva o slot simultaneamente.
- `unsafe read_token`: extrai o elemento pelo token.
- `unsafe drop_token`: descarta o token de slot não lido; deve ser chamado quando `CLAIM_ON_SELECT` é true.

`CLAIM_ON_SELECT` é true em `MpmcRing`, `OneMpmc` e `MpmcSeg`; nas demais implementações é false.

`CachePad<T>` alinha o valor à linha de cache; `CachePad::new` constrói; `into_inner` extrai o valor interno.

### Espera inter-processo

`OsSharedPark` implementa `wait_u32`, `wake_one` e `wake_all` de `hio_trait::SharedPark`. macOS resolve `os_sync_wait_on_address` via `dlsym`; Linux usa `FUTEX_WAIT_BITSET` com prazo de relógio monótono; Miri usa uma tabela intra-processo; demais sistemas retornam `Unsupported`.

`ShmParkTable<BUCKET>` é a tabela de contagem de espera no cabeçalho da região compartilhada, contendo `magic`, `region_hash` e `wait_cnt_li`; `init_in_place(region_hash)` completa a inicialização. Em cada palavra de bucket, o epoch rotativo ocupa os 16 bits superiores e a contagem de espera do epoch atual ocupa os 16 bits inferiores; `waiter_epoch` e `waiter_count` leem as duas metades respectivamente; `pack_waiter(epoch, cnt)` empacota conforme esse layout. A espera inter-processo no Windows rotaciona 16 semáforos nomeados por `epoch & 15`; endereços distintos no mesmo bucket não se roubam despertar mutuamente.

`ShmParkCtx { table, base_addr }` associa a tabela de espera ao endereço base do mapeamento do processo atual; `rel_offset` converte um endereço atômico em deslocamento dentro do mapeamento.

### Anéis de memória compartilhada e estruturas paginadas

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

O endereço base da região compartilhada de `ShmSpscRing` e `ShmMpscRing` é alinhado a no mínimo 128 bytes; `ShmRingHdr`, `ShmProducerLine` e `ShmConsumerLine` estão em deslocamentos 0, 128 e 256, respectivamente. Os tipos de elemento dos dois anéis e de `ShmPagedSlab` exigem `Copy`.

Construção e anexação:

- `required_byte_len(cap)` retorna o número exato de bytes.
- `init_in_slice` inicializa em fatia gravável.
- `unsafe init_raw` inicializa em ponteiro de mapeamento bruto.
- `unsafe attach_raw` e `unsafe attach_shm` anexam em mapeamento já inicializado; `attach_shm` recebe `hio_trait::ShmRegion`.

`ShmSpscRing` oferece `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` e `cap`. `ShmMpscRing` oferece `try_push`, `try_pop`, `len`, `is_empty` e `cap`.

O anel SPSC isola o estado de produtor e consumidor, adequado para um anel por PID de processo de trabalho. O anel MPSC pressupõe confiança mútua entre produtores: se um produtor falhar após reivindicar `tail` mas antes de publicar `slot.turn`, o consumidor ficará parado naquele slot incompleto.

`ShmPagedSlab` aloca slots em uma região pré-mapeada fixa e oferece `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` e `for_each_live`.

O estado do slot é marcado por `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` e `TAG_RETIRED`; ao atingir `GEN_MAX`, a geração é aposentada permanentemente. `ShmHandle` empacota número de página, número de slot e geração, oferecendo `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` e `from_u64`.

`ShmError` contém `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` e `SlabFull`. `ShmSlabHdr` e `ShmSlabSlot` são as estruturas exportadas de cabeçalho e slot da slab.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
