[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Camada de base de buffers do runtime hio, fornecendo armazenamento alinhado, vistas compactas, proprietários locais não atômicos, pool de blocos de página alinhados e compositores de leitura/escrita sem caixas.

Em chamadas de leitura/escrita do tipo concluída, enquanto o núcleo detém o buffer, o espaço de usuário não pode reter ponteiros exclusivos; ao retornar, o buffer deve ser devolvido inalterado. `hio_buf` codifica essas restrições em tipos: endereços são estáveis ao longo do ciclo de vida, a posse é transferida integralmente e reconstruída, e falhas ou cancelamentos não vazam alocações.

## Características principais

- Transições sem aliasing: o token detém a posse integral do bloco; durante o uso pelo núcleo, não há referências penduradas.
- Endereços estáveis: a carga embutida é promovida a um bloco compartilhado antes de ser entregue ao núcleo; a remoção do token não invalida ponteiros.
- Vistas compactas: deslocamentos são armazenados em `u32`; subdivisões repetidas não alocam.
- Contagem não atômica: em núcleo único, a contagem de proprietários usa inteiros comuns, evitando instruções atômicas.
- Pool zero-copy: o congelamento transfere apenas a posse; o bloco é devolvido quando a última vista é liberada.
- Reciclagem ociosa: a decisão entre desmapear ou descartar páginas residentes in loco é baseada no nível alto ativo.
- Falhas não perdem o buffer: o compositor devolve o erro junto com o buffer.
- Opcional `bytes`: fornece wrappers para `Bytes` e `BytesMut`.

## Layout de arquivos

- `src/lib.rs`: exportação de módulos; todos os tipos públicos são importados da raiz do crate.
- `src/error.rs`: `BufError` e a conversão para `io::Error`.
- `src/sys.rs`: syscalls privados, dica de página grande, mapeamento e liberação de blocos de página, descarte de páginas residentes.
- `src/raw.rs`: `IoPair`, e `ByteBuf` e `ByteBufMut` sob a dependência opcional `bytes`.
- `src/aligned.rs`: `ALIGN_4K` e `AlignedBuf`.
- `src/slice.rs`: `Slice` e as traits de extensão de subdivisão para leitura e escrita, `IoBufExt` e `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` e os tokens `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` e `CLASS_CNT`.
- `src/comb.rs`: quatro traits de compositor, além de `copy_managed` e `copy_managed_pooled`.
- `examples/buf_basic.rs`: demonstração completa e executável.

## Uso e interface

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Para uma demonstração completa e executável, veja [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Interface

### Armazenamento alinhado

O endereço inicial de `AlignedBuf` é alinhado a `ALIGN_4K` (4096 bytes); a struct ocupa 24 bytes e permite leitura/escrita direta; ela detém a alocação do bloco inteiro, pode ser movida entre threads, mas não compartilha bytes graváveis.

- `try_with_cap` / `with_cap`: aloca `cap` bytes com comprimento visível nulo; quando o layout não é representável, o primeiro retorna `BufError::CapOverflow` e o segundo entra em pânico.
- `with_zeroed`: aloca `cap` bytes com inicialização em zero; o comprimento visível é igual à capacidade.
- `from_slice`: aloca e copia `src`; o comprimento visível é igual ao comprimento da fatia.
- `cap` / `len` / `is_empty`: capacidade, comprimento visível e verificação de vazio.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: endereço do primeiro byte e prefixo visível.
- `clear` / `truncate` / `set_len`: oculta todos os bytes, trunca e ajusta o comprimento visível; `set_len` é `unsafe` e, ao exceder a capacidade, trunca para a capacidade.
- `hint_hugepage`: solicita ao núcleo que respalde a alocação com páginas grandes; `false` indica não suportado, rejeitado ou sem bytes para hint.

O valor nulo usa um ponteiro pendurado com endereço `ALIGN_4K`; fatias de comprimento zero ainda são válidas; `Deref`, `AsRef` e `AsMut` apontam para o prefixo visível. O token `IoBuf` é composto por endereço, capacidade e comprimento; `IoBufMut` entrega adicionalmente a capacidade integral ao núcleo.

### Vistas compactas

`Slice<B>` armazena `start..end` sobre o buffer subjacente; os dois deslocamentos são compactados em `u32`; `Slice<Vec<u8>>` ocupa exatamente 32 bytes; subdivisões adicionais não alocam.

- `Slice::new` / `new_mut`: verificam a faixa contra o prefixo inicializado e a capacidade gravável, respectivamente; estouro retorna `BufError::SliceOutOfBound`, e deslocamento final que não cabe em `u32` retorna `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recupera ou empresta o proprietário; os dois últimos saem da vista.
- `start` / `end` / `range`: deslocamentos absolutos da vista no buffer subjacente.
- `sub_slice` / `sub_slice_mut` / `flatten`: continuam a subdividir, ou unem duas camadas de vistas em uma.
- `IoBufExt::try_slice` / `slice`: cria vistas para cada buffer de somente leitura; `slice` entra em pânico ao estourar.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: cria vistas graváveis para cada buffer gravável.

`Slice` implementa `IoBuf`, `IoBufMut` e `SetLen`: ao desmontar, o endereço subjacente é avançado para o início visível; o token detém a alocação integral do bloco; ao reconstruir, a mesma vista é recuperada a partir do token.

### Vetor de dois segmentos

`IoPair<A, B>` é um par de buffers com campos públicos; os dois segmentos podem ser submetidos em uma única chamada.

- `new` / `into_inner`: encapsula e recupera os dois proprietários.
- `IoVecBuf`: `vec_len` é sempre 2, `total_len` é a soma dos dois comprimentos inicializados, `into_raw_vec` grava no máximo duas entradas.
- `IoVecBufMut`: `total_cap` é a soma das duas capacidades, `into_raw_mut_vec` grava no máximo duas entradas graváveis, `set_vec_len` preenche o primeiro segmento antes de alocar o segundo.

Após a desmontagem do primeiro buffer, um guardião retém o token; se a desmontagem do segundo entrar em pânico, o guardião restaura o primeiro — sem vazamento nem liberação duplicada.

### Proprietários locais

`LocalBuf` e `LocalBufMut` pertencem a um único núcleo; a contagem de referências fica em `Cell<u32>`; os tipos não são nem `Send` nem `Sync`.

`LocalBuf` tem três modos de armazenamento: cargas de até 23 bytes (`INLINE_CAP`) ficam na própria estrutura; cargas estáticas emprestam de `&'static [u8]`; cargas maiores vão para blocos compartilhados. Blocos compartilhados possuem dois tipos de cabeçalho: o bloco comum aloca os 16 bytes de `RcShared` junto com a carga na mesma alocação; o cabeçalho destacado `DetachedShared` é alocado separadamente e aponta para um bloco nu de tamanho exato. Apenas `LocalBuf` implementa `Clone`: carga embutida é copiada byte a byte, carga estática é compartilhada e bloco compartilhado incrementa o contador.

- `new` / `from_static`: valor nulo não aloca; carga estática não é copiada.
- `copy_from_slice`: copia a carga para o valor embutido ou para um bloco compartilhado comum.
- `from_vec`: cargas de até `INLINE_CAP` são copiadas de forma embutida; cargas maiores assumem diretamente a alocação na pilha do `Vec`, sem copiar nem realocar; vetores vazios são tratados como cópia comum e liberados por conta própria.
- `len` / `is_empty` / `as_slice`: bytes visíveis.
- `slice`: carga embutida é copiada para um novo valor embutido; cargas estáticas e blocos compartilhados são compartilhados com zero-copy; em blocos compartilhados, a contagem é incrementada antes de avançar o ponteiro.
- `split_to` / `split_off`: divide os bytes visíveis em duas partes na posição indicada; blocos compartilhados apenas incrementam a referência e movem o ponteiro; cargas embutidas são copiadas in loco.
- `try_into_mut`: só tem sucesso quando a carga é um bloco compartilhado comum ou um bloco de cabeçalho destacado com `ref_cnt == 1`; embutida, estática, com outros proprietários ainda remanescentes e blocos de pool são devolvidos sem alteração. Blocos de cabeçalho destacado se desacoplam simultaneamente do cabeçalho, sendo restaurados como buffer escriturável sem cabeçalho, mantendo o endereço base e a capacidade originais. Em caso de sucesso, com `len > 0` a região de `ptr` até o fim do bloco é gravável; com `len == 0` o prefixo é recuperado diretamente.

`IoBuf::into_raw` de `LocalBuf` promove uma carga embutida não nula para um bloco compartilhado antes; a remoção do token não invalida o endereço entregue ao núcleo. Carga embutida vazia retorna um endereço pendurado de comprimento zero. O token `LocalRaw` detém integralmente o valor original; `from_raw` recupera diretamente.

`LocalBufMut` não tem caminho embutido nem implementa `Clone`: `with_cap`, quando `cap > 0`, aloca diretamente um bloco nu sem cabeçalho com exatamente `cap` bytes, sem adicionar qualquer cabeçalho, de modo que um pedido de 4 KiB cai exatamente na classe de tamanho de 4 KiB do alocador; `cap == 0` não aloca, igual a `new`. A destruição em exclusão libera o bloco nu diretamente.

- `len` / `cap` / `is_empty` / `remaining_mut`: comprimento visível, capacidade, verificação de vazio e espaço gravável restante.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: leitura/escrita e ajuste de comprimento dos bytes visíveis; `set_len` é `unsafe`.
- `clear`: esconde todos os bytes e, quando é o único proprietário, devolve o prefixo liberado no início do bloco para a capacidade; blocos de cabeçalho destacado se desacoplam simultaneamente do cabeçalho, voltando ao estado sem cabeçalho.
- `reserve`: quando a capacidade restante é suficiente, não há alocação; se é o único proprietário e o bloco inteiro comporta, o prefixo é movido de volta para o início do bloco e o prefixo é recuperado; caso contrário, aloca-se um novo bloco nu com capacidade igual ao máximo entre `len + additional`, `GROW_MIN` (64) e o dobro da capacidade anterior, e em seguida copia-se o prefixo.
- `put_slice` / `put_u8`: garante espaço antes de acrescentar.
- `split_to_frozen` / `freeze`: congela os primeiros `at` bytes ou a faixa inteira em um `LocalBuf` somente leitura, compartilhando o mesmo bloco com o valor mutável sem sobreposição de faixas; blocos sem cabeçalho ganham um cabeçalho destacado na primeira vez que são compartilhados; `freeze` passa a copiar de forma embutida e libera o bloco nu quando a carga não excede `INLINE_CAP`.

`LocalMutRaw` é o token entregue ao núcleo; `into_raw` de `LocalBufMut` entrega o prefixo visível, e `into_raw_mut` entrega a capacidade integral.

### Pool de blocos de página

`SizeClass` são cinco classes de tamanho de bloco; `CLASS_CNT` é 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` é, respectivamente, 1, 2, 4, 16 e 64 KB.
- `block_per_arena`: as três primeiras classes têm 64 blocos por arena de página; `K16` tem 32; `K64` tem 16.
- `arena_byte_len`: tamanho do bloco vezes número de blocos, sempre múltiplo inteiro de 4 KB.
- `for_size`: a menor classe que comporta o tamanho; zero ou acima de 64 KB retorna `None`.

`PoolCfg` descreve a política de reciclagem; `new` por padrão não retém arenas de blocos de página; a reciclagem ocorre apenas após dois ciclos ociosos consecutivos.

- `with_min_keep_arena` / `min_keep_arena`: número mínimo de arenas de blocos de página mantidas em repouso por classe.
- `with_idle_tick_min` / `idle_tick_min`: quantos ciclos ociosos consecutivos antes de permitir a reciclagem.

`BufPool` mantém cinco faixas de regiões de blocos de página dentro de um único núcleo; cada região de blocos de página é mapeada diretamente do kernel, e o estado dos blocos é empacotado em um bitmap de `u64`: os bits de disponibilidade das primeiras 64 regiões de blocos de página ficam embutidos no bucket, e os demais vão para um bitmap suplementar. Alocação e devolução são caminhos quentes embutidos; na devolução, apenas quando uma região de blocos de página passa de totalmente cheia a ter blocos livres é que se escreve o bit de disponibilidade — nas demais situações o bitmap não é tocado. O estado do bucket fica em `UnsafeCell`; cada operação toma um empréstimo exclusivo uma única vez dentro da mesma chamada e encerra imediatamente, sem gerar conflitos de empréstimo nem incorrer nas verificações em tempo de execução do `RefCell`; `handle_cnt` fica no primeiro campo da estrutura, compartilhando a primeira linha de cache com o contador do `Rc` e os campos quentes do primeiro bucket; o caminho de devolução o lê primeiro antes de decidir se precisa tocar o estado de ociosidade.

- `new` / `with_cfg` / `cfg`: cria o pool e lê ou define a política.
- `alloc` / `alloc_for`: empresta um bloco da classe indicada ou da menor classe que comporta o tamanho; o segundo retorna `None` para zero e tamanhos excedentes.
- `trim_idle_rss`: recebe leituras monotônicas em nanossegundos, estima o nível alto por média móvel exponencial ponderada em inteiros, desmapeia arenas de blocos de página ociosas ou descarta páginas residentes in loco; retorna a quantidade reciclada.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocos ativos, arenas mapeadas e bytes mapeados.
- Clonagem apenas incrementa a contagem de handles; na liberação do último handle, arenas totalmente ociosas são desmapeadas imediatamente, e arenas em uso se liberam sozinhas quando o último bloco é devolvido.
- Implementa `ReclaimHook`; `on_reclaim` encaminha para `trim_idle_rss`.

`PooledBuf` é um bloco gravável emprestado; destruição, congelamento ou liberação do token devolvem o bloco à arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: comprimento visível, tamanho do bloco, classe e ajustes de comprimento.
- `as_slice` / `as_mut_slice` / `set_len`: bytes visíveis e ajuste de comprimento `unsafe`.
- `freeze`: congela os bytes visíveis num `LocalBuf`, substituindo o cabeçalho por um cabeçalho de bloco com callback de liberação personalizado; mesmo com todos os handles do pool liberados, a destruição da última vista devolve o bloco à arena correta; valores nulos são devolvidos diretamente.
- Implementa `IoBuf`, `IoBufMut` e `SetLen`; o token `PooledRaw` detém o bloco integral.

### Compositores

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` e `WriteAtRentExt` são implementados automaticamente para todos os fluxos correspondentes, retornando `impl Future` nativo, sem caixa.

- `read_exact`: preenche `0..buf_cap()`; na primeira passagem, o buffer é entregue diretamente ao stream, sem envolver em `Slice`; preenchido, retorna imediatamente — somente leitura parcial ou `Interrupted` entra no laço de continuação; capacidade zero tem sucesso direto; acima de `u32::MAX` é rejeitado antes de submeter; se a fonte termina antes, retorna `UnexpectedEof`; se o stream reduz o buffer, retorna `InvalidData`.
- `write_all`: escreve todo o prefixo inicializado; na primeira passagem, o buffer é entregue diretamente, e se a escrita for concluída de uma só vez, retorna; se o destinatário não aceitar nenhum byte, retorna `WriteZero`.
- `write_vec_all`: escreve o vetor inteiro conforme `total_len`; após escrita parcial, um cursor interno oculta os bytes aceitos e a próxima rodada continua da posição correta.
- `read_exact_at`: leitura posicionada contínua a partir de `off` com `&self`; o deslocamento avança conforme o progresso; soma de deslocamentos que excede `u64` reporta `BufError::OffsetOverflow`.
- `write_all_at`: escrita posicionada exclusiva com `&mut self`, evitando intercalação de escritas no mesmo handle.

Em caso de erro, o buffer é devolvido junto com o erro em todos os métodos.

### Cópia gerenciada

`copy_managed` e `copy_managed_pooled` escrevem na saída cada janela emprestada pelo leitor gerenciado: a janela é primeiro copiada para um buffer de passagem, depois aposentada via `consume`, e então submetida à escrita — assim a escrita não retém o buffer circular do leitor.

- `copy_managed`: na primeira rodada aloca um buffer temporário `LocalBufMut` sem cabeçalho com 64 KB fixos; nas rodadas seguintes, faz `clear` e depois `put_slice`.
- `copy_managed_pooled`: na primeira rodada busca no pool o menor bloco que comporta a janela; à medida que a janela cresce, escala até `K64`; exceder todas as classes reporta `InvalidInput`; o bloco de passagem vem do pool e é devolvido imediatamente em falha ou cancelamento.
- Ambos retornam o total de bytes aceitos pela saída; contagem que excede `u64` reporta `InvalidData`.

A única diferença entre os dois é a origem do buffer de passagem: o primeiro cria um bloco de heap próprio, o segundo reaproveita blocos do pool.

### Handles de bytes opcionais

Com a dependência opcional `bytes` habilitada, `ByteBuf` encapsula `Bytes` imutável e `ByteBufMut` encapsula `BytesMut`; ambos são `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, com conversão bidirecional para `Bytes`; implementa `IoBuf`, sendo o token o próprio `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementa `IoBuf`, `IoBufMut` e `SetLen`, com endereço gravável cobrindo a capacidade integral.

### Erros

`BufError` tem três variantes: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` e `OffsetOverflow { off, delta }`; na conversão para `io::Error`, todas são mapeadas para `InvalidInput`.
