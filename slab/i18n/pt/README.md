[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Camada base de baixa memória do runtime hio, fornecendo três estruturas para o event loop de núcleo único: lista de espera intrusiva, slots em voo com gestão por páginas e tabela que cacheia o estado de prontidão dos descritores.

Syscalls de tipo completion retêm buffers e estruturas de plataforma até o retorno, mas a tarefa pode ser cancelada antes; o escalonador ainda precisa drenar os wakers em ordem FIFO e manter eventos de borda reportados uma única vez pelo kernel no lado do usuário. As três estruturas pertencem a um único núcleo e não são compartilhadas entre threads.

## Características principais

- Lista de espera intrusiva: `LinkNode` ocupa 16 bytes, posicionado por ponteiros anterior e posterior com deslocamento fixo; a lista não possui elementos, e `DrainGuard` implementa drenagem FIFO segura a reentrância via sentinela, permitindo que callbacks enfileirem após a sentinela.
- Slots em voo: `InFlightSlot` tem exatamente 64 bytes; `SlotCtx` está no deslocamento 0, e a estrutura de sobreposição da plataforma pode passar o endereço do slot diretamente ao kernel.
- Carga órfã: ao cancelar, cargas com tamanho não superior a 24 bytes e alinhamento não superior a 8 bytes são armazenadas inline; as demais são emboxed; ambas só são liberadas na chegada da completion, e a destruição permanece no núcleo proprietário.
- Slab paginada: 4 KB por página, 64 slots por página; dois níveis de bitmap de `u64` usam uma chamada a `trailing_zeros` cada para localizar a página livre e o slot livre.
- Reciclagem adaptativa: `PagedSlab::reclaim_idle` estima o número de slots ativos com EWMA inteiro e libera apenas páginas com máscara totalmente preenchida.
- Prevenção ABA: o maior código de página reciclada eleva o `gen_floor` monótono; novas páginas começam com código mais alto, completamentos tardios não acertam slots reutilizados.
- Cache de prontidão: `ReadySlot` não excede 48 bytes, armazenando `ReadyMask`, contagem de bytes legíveis e wakers dos lados de leitura e escrita; a reciclagem de segmentos também exige todos os slots vazios.
- Verificação de vivência em comparação única: o slot insere o código nos 32 bits baixos de uma palavra de 64 bits, reservando o bit mais significativo como marcador de livre; chaves acima de `GEN_MAX` são rejeitadas antes; uma comparação basta para determinar se ainda é válido — slots livres, slots aposentados e entradas vazias no diretório não correspondem a nenhuma chave, impedindo eventos tardios e chaves falsas.
- Cache do slot recente: o slot mais recentemente entregue ou liberado, com seu endereço e chave, permanece na tabela; seu registro e desregistro não leem o diretório nem tocam o bitmap; ao fechar uma conexão, o acerto é exatamente a linha de cache pré-aquecida no accept.
- Sem dependências externas: usa apenas a biblioteca padrão e as asserções de layout de `hio_trait`, sem introduzir locks, tipos atômicos ou tipos compartilhados entre núcleos.
- Layout em tempo de compilação: estruturas-chave têm tamanho em bytes e alinhamento fixados por `assert_size!` e `assert_align!`.

## Layout de arquivos

- `src/lib.rs`: exportação de módulos; todos os tipos públicos são importados da raiz da crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` e `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 bytes, chave de código e contexto de carga órfã.
- `src/paged.rs`: páginas de 4 KB, bitmap de dois níveis e reciclagem por página.
- `src/ready.rs`: slots de prontidão de até 48 bytes, diretório de segmentos e cache de prontidão.
- `examples/slab_basic.rs`: demonstração completa e executável.

## Uso e interface

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

Demonstração completa em [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interface

### Lista intrusiva

`LinkTarget` especifica o deslocamento em bytes do `LinkNode` embutido via `NODE_OFFSET`; uma vez que um valor entra na lista, ele deve manter endereço fixo — a demonstração usa `Box` com pin para isso.

`IntrusiveList<T>` não possui elementos; apenas reescreve ponteiros de nós.

- `new` / `is_empty`: cria lista vazia e verifica se está vazia.
- `push_back` / `push_front`: insere na cauda ou na cabeça; o chamador garante que o alvo é fixo e não está em outra lista.
- `peek_front` / `peek_back`: lê o alvo da cabeça ou da cauda sem removê-lo.
- `pop_front` / `pop_back`: remove e retorna o alvo.
- `remove`: remove o alvo especificado em tempo constante; retorna `false` se não está na lista.
- `detach_all`: retira a lista inteira em tempo constante, deixando a original vazia.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: a sentinela marca o limite de drenagem da rodada atual no fim da lista; apenas elementos antes da sentinela são removidos.

`DrainGuard::new` pendura a sentinela no fim da lista; `pop_next` retorna em sequência os elementos antes da sentinela; a destruição do guard remove a sentinela. Durante a drenagem, callbacks só podem `push_back` ou `remove`; novos elementos caem após a sentinela e não estendem a rodada atual.

### Slots em voo

`SlotState` é `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` e `OrphanNotif`.

`InFlightSlot` tem 64 bytes fixos; estado e marcador de órfão são empacotados no mesmo byte.

- `new`: cria slot livre com o código especificado.
- `arm`: o slot passa de livre para `Submitted`, registrando o tipo de operação e o marcador auxiliar.
- `register_waker` / `complete` / `complete_notif`: registra o waker e aplica a completion; operações em duas fases primeiro entram em `PendingNotif`, e a segunda fase só desperta na completion.
- `take_result`: após a completion, extrai o código de resultado e a flag de completado.
- `abandon`: transfere a carga quando a tarefa é descartada; cargas com tamanho ≤ 24 bytes e alinhamento ≤ 8 bytes são armazenadas inline, as demais são emboxed; a destruição só ocorre na completion — retornar `true` indica que o slot pode ser liberado imediatamente.
- `abandon_keep_ctx`: quando o kernel ainda detém a estrutura de sobreposição do contexto, apenas altera o estado sem gravar a carga.
- `reset_free`: limpa o slot e avança o código; quando o código é esgotado, relata que não é reutilizável.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lê estado, marcador e código.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obtém o endereço bruto do contexto; `gen_raw` / `is_free_raw` lê o código e o estado de livre sem formar referência.

`SlotCtx` é uma union de 32 bytes; o deslocamento 0 coincide com o endereço do slot.

- `empty` / `is_inline`: cria contexto vazio e verifica se a carga pode ser inline.
- `raw_ptr`: visão bruta de 32 bytes para a plataforma.
- `store_orphan` / `drop_orphan`: grava a carga órfã e instala a destruição, ou libera no núcleo proprietário.

`SlotKey` é composto por `idx` e `r#gen`; `encode` / `decode` converte entre palavra de 64 bits e chave. `CompleteAction` é `None`, `Wake` e `ReleaseSlot`.

### Slab paginada

`PagedSlab` gerencia 64 slots em voo em páginas de 4 KB; `SLOT_PER_PAGE` é o número de slots por página; `Page` é o tipo de layout da página, assercionado em tempo de compilação como 4096 bytes com alinhamento 4096.

- `new` / `with_min_keep_page`: cria a tabela e define o número mínimo de páginas a manter.
- `alloc` / `free`: aloca slot carregado e retorna a chave, ou libera pela chave; slots com código esgotado são aposentados e não retornam ao bitmap de livres.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obtém ponteiro bruto, visão compartilhada ou visão exclusiva pela chave; chaves expiradas retornam `None`.
- `reclaim_idle`: recebe relógio monotônico em nanos, libera páginas totalmente vazias conforme a meta EWMA e retorna o número de páginas.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: slots ativos, páginas ativas, bytes alocados e ponto de partida do código para novas páginas.

### Tabela de prontidão

`ReadyTable` armazena o estado de descritores em segmentos de 64 slots; `READY_PER_SEG` é o número de slots por segmento.

- `new` / `with_min_keep_seg`: cria a tabela e define o número mínimo de segmentos a manter.
- `register` / `unregister`: registra descritor e retorna `ReadyKey`, ou desregistra pela chave e avança o código; o slot mais recentemente liberado tem prioridade de entrega, os demais pegam o menor slot livre.
- `mark_ready`: mescla bits de prontidão com a dica de bytes legíveis e retorna os wakers despertos nos lados de leitura e escrita.
- `take_rd_hint` / `peek_rd_hint`: remove ou lê a dica de bytes legíveis; chaves expiradas retornam `None`.
- `poll_read` / `poll_write`: se estiver pronto, retorna a máscara em cache; caso contrário, registra o waker atual e retorna `Pending`; chaves expiradas retornam `Ready(None)`.
- `clear_ready`: remove os bits de prontidão especificados; ao limpar o bit de legível, descarta a dica de bytes.
- `reclaim_idle`: libera segmentos totalmente vazios e retorna o número de segmentos; segmentos com slots aposentados são mantidos.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: ponteiro bruto e estatísticas de ativos.

`ReadyMask` é um conjunto fechado de 4 bits (armazenado em `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` e `ERR` são bits fixos; `from_raw` descarta bits desconhecidos; `raw`, `is_empty`, `has`, `has_any`, `union` e `without` fornecem operações de bits; também implementa `BitOr`, `BitOrAssign` e `BitAnd`.

`ReadyKey` é composto por `idx` e `r#gen`; `encode` / `decode` converte entre palavra de 64 bits e chave. O código não excede `GEN_MAX` (2³¹ − 1); slots que atingem o topo são aposentados e não entregues mais. `ReadySlot` fornece `new`, `r#gen`, `rd_hint` e `ready_mask`.
