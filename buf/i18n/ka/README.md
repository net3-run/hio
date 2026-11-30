[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio-ის რუტინის ბუფერული ბაზის ფენა, რომელიც ერთძაფიან ევენტ-და循-საბუდარს უზრუნველყოფს: გასწორებულ შენახვას, კომპაქტურ ხედებს, არატომურ ლოკალურ საკუთრებას, გვერდზე გასწორებულ გვერდ-ბლოკების პულისას და აპარატულ-მუხლად მოვალეობის საკომბინატორებს წაკითხვისა და ჩაწერისთვის.

დასრულებითი ტიპის წაკითხვა-ჩაწერის გამოძახების დროს, როდამდე ბირთვი ბუფერს უдержებს, მომხმარებლის სივრცეში ექსკლუზიური მითითების გატოვება ვერ ხერხდება; დაბრუნების შემდეგ ბუფერი უნდა სათავად ჩაგამდოს. `hio_buf` ამ შეზღუდვებს ტიპებში კოდებს: მისამართი სიცოცხლის მდგომარეობის განმავლობაში სტაბილურია, საკუთრება მთლიანად გადაეცემა და შემდეგ აღდგება, ფრთქობა ან შეწყვეტა გამოყოფის გაჟონვას არ იწვევს.

## მთავარი მახასიათებლები

- გადაცემაში ფსევდონიმის არ გიტოვებს: ტოკენი მთლიანი ბლოკის საკუთრებას უдержებს, ბირთვის გამოყენების დროს აფარული მითითებები არ არსებობს.
- მისამართის სტაბილურობა: ჩაშენებული მტვირთავი ბირთვში გადაცემამდე ჯამურ ბლოკში ამაღლდება, ტოკენის აყენება მითითების არასწორადებას არ ქმნის.
- კომპაქტური ხედები: ცხრილები `u32`-ში ინახება, ხშირი განთამება გამოყოფას აღარ მოითხოვს.
- არატომური მთვლა: ერთი ბირთვით სივრცეში მფლობელთა რაოდენობა ჩვეული მთლიანთი იგულისხმება, ატომური ბრძოლვები მხრზე არ გამოიყენება。
- პულური ნულოვანი კოპირება: გაყინვა მხოლოდ საკუთრებას ატარებს, ბლოკი უკან ბრუნდება, როცა ბოლო ხედი გათავისდება.
- თავისუფალი დაბრუნება: აქტიური მაღალი წყლის ნიშანიდან მიმდინარეობს გადაწყვეტა, განუკავიერება (unmap) დაუკარგავად, თუ მუდმივ გვერდებზე ადგილზე გაგდება。
- ფრთქობა ბუფერს არ წაიღებს: კომბინატორი შეცდომასა და ბუფერს ერთად ჩაგაქრობს。
- არჩევითი `bytes`: აწვდის `Bytes`-ისა და `BytesMut`-ის მფარველებს。

## ფაილების განლაგება

- `src/lib.rs`: მოდულის ექსპორტი; ყველა პოუბლიკური ტიპი კრეტის ფესვიდან იტანება。
- `src/error.rs`: `BufError` და მისი `io::Error`-ში გადაქცევა。
- `src/sys.rs`: პირადი სისტემური გამოძახებები, დიდი გვერდების ლიმიტი, გვერდ-ბლოკების მობილიზა და გათავისდება, მუდმივი გვერდების განუკარგება。
- `src/raw.rs`: `IoPair`, ასევე არჩევითი `bytes` დეპენდენციის ქვეშ `ByteBuf` და `ByteBufMut`。
- `src/aligned.rs`: `ALIGN_4K` და `AlignedBuf`。
- `src/slice.rs`: `Slice` და განყოფილების გაფართოებები წაკითხვისა და ჩაწერის ორივე მხარეს — `IoBufExt` და `IoBufMutExt`。
- `src/local.rs`: `LocalBuf`, `LocalBufMut` და ტოკენები `LocalRaw`, `LocalMutRaw`。
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` და `CLASS_CNT`。
- `src/comb.rs`: ოთხი კომბინატორის ტრიტი, გარდა ამისა `copy_managed` და `copy_managed_pooled`。
- `examples/buf_basic.rs`: სრული სამუშაო დემონსტრაცია。

## გამოყენება და ინტერფეისები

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

სრული სამუშაო დემონსტრაცია ნახვა [examples/buf_basic.rs](../../examples/buf_basic.rs)-ში。

## ინტერფეისები

### გასწორებული შენახვა

`AlignedBuf`-ის საწყისი მისამართი `ALIGN_4K`-ზე (4096 ბაიტი) გასწორებულია; სტრუქტურა 24 ბაიტს იკავებს და პირდაპირი წაკითხვა-ჩაწერისთვის არის მზად; მას მთლიანი გამოყოფის ექსკლუზიური მფლობელია, ძაფებს შორის გადაადგილებით შესაძლებელია, მაგრამ ჩაწერადი ბაიტები ჯამში არ იზიარება。

- `try_with_cap` / `with_cap`: აყოფს `cap` ბაიტს, ხილური სიგრძე ნულოვანია; თუ განლაგება წარმოადგენის შეუძლებელია, პირველი `BufError::CapOverflow`-ს ბრუნვდება, მეორე პირდაპირ პანიკას ხდის。
- `with_zeroed`: აყოფს `cap` ბაიტს და ნულოვანად ინიციალიზებს; ხილური სიგრძე ტევრადობას უდრის。
- `from_slice`: აყოფს და `src`-ს კოპირებს; ხილური სიგრძე სლაისის სიგრძეს უდრის。
- `cap` / `len` / `is_empty`: ტევრადობა, ხილური სიგრძე და ცარილობის შემოწმება。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: პირველი ბაიტის მისამართი და ხილული წინა ნაწილი。
- `clear` / `truncate` / `set_len`: ყველა ბაიტის დამალვა, შემოკლება, ხილური სიგრძის მორიგება; `set_len` არის `unsafe` და ტევრადობის გადახტომის შემთხვევაში ტევრადობაზე შემოკლდება。
- `hint_hugepage`: ბირთვიდან ითხოვს, რომ აღნიშნული გამოყოფა დიდი გვერდებით მხარდაჭერულ იყოს; `false` ნიშნავს, რომ ურთულესია, უარყოფილია ან ბაიტები სათქმელად არ არსებობს。

ცარიელი მნიშვნელობა იყენებს `ALIGN_4K` მისამართზე აფარულ მითითებას; ნულოვანი სიგრძის სლაისი მაინც ვალიდურია。`Deref`, `AsRef` და `AsMut` ყველა ხილულ წინა ნაწილზე მიუთითებს。`IoBuf`-ის ტოკენი არის მისამართი, ტევრადობა და სიგრძე; `IoBufMut` გარდა ამისა, მთლიან ტევრადობას ბირთვს აბარებს。

### კომპაქტური ხედები

`Slice<B>` ქვედა საფენ ბუფერზე ინახავს `start..end`-ს; ორივე ცხრილი `u32`-ში იხეშება。`Slice<Vec<u8>>` ზუსტად 32 ბაიტია; ხელახალი განთამება გამოყოფას არ მოითხოვს。

- `Slice::new` / `new_mut`: შესაბამისად, ინიციალიზებული წინა ნაწილისა და ჩაწერადი ტევრადობის მიხედვით ზღვრებს აკონტროლებს; ზღვრის გადახტომა `BufError::SliceOutOfBound`-ს ბრუნვდება, ხოლო ბოლო ცხრილის `u32`-ში შეტევა უმمكنოდ, `CapOverflow`-ს ბრუნვება。
- `into_inner` / `as_inner` / `as_inner_mut`: მფლობელის მორბენება ან საყავირობითი; ბოლო ორი ხედს იშლება。
- `start` / `end` / `range`: ხედის აბსოლუტური ცხრილები ქვედა საფენ ბუფერში。
- `sub_slice` / `sub_slice_mut` / `flatten`: განთაების გაგრძელება, ან ორი ფენის ხედების ერთ ფენაში შეცვლა。
- `IoBufExt::try_slice` / `slice`: ყოველი უცვლელი ბუფერისთვის ხედის გამოტანა; `slice` ზღვრის გადახტომისას პანიკას ხდის。
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ყოველი ჩაწერადი ბუფერისთვის ჩაწერადი ხედის გამოტანა。

`Slice` `IoBuf`-ს, `IoBufMut`-ს და `SetLen`-ს ახორციელებს: დაშლისას ქვედა საფენი მისამართი ხილულ საწყისში წინ გადაინაცვლებს, ტოკენი მთლიან გამოყოფას უдержებს, აღდგენისას იგივე ხედი ტოკენიდან ხელახლა ქმნის。

### ორსექციური ვექტორი

`IoPair<A, B>` ორი ბუფერის ბინომიაა, სავებები პოუბლიკურია; ერთი გამოძახებით ორივე სექცია მიწოდებადი აქვს。

- `new` / `into_inner`: ორივე მფლობელის შემფარვასა და მორბენება。
- `IoVecBuf`: `vec_len` ყოველთვის 2-ია, `total_len` ორივე ინიციალიზებული სიგრძის ჯამია, `into_raw_vec` მაქსიმუმ ორ მონაკვეთს წერს。
- `IoVecBufMut`: `total_cap` ორივე ტევრადობის ჯამია, `into_raw_mut_vec` მაქსიმუმ ორ ჩაწერად მონაკვეთს წერს, `set_vec_len` ჯერ პირველ სექციას სავსევს, შემდეგ მეორეს აყოფს。

პირველი ბუფერის დაშლის შემდეგ თავჯდომარე თავიდან ტოკენს უдержებს; მეორე დაშლისას პანიკის შემთხვევაში თავჯდომარე პირველს აღადგენს — არ გაჟონვას და არაორმაგ გათავისდევას არ იწვევს。

### ლოკალური საკუთრება

`LocalBuf` და `LocalBufMut` მხოლოდ ერთ ბირთვს ეკუთვნის; მითითების რაოდენობა `Cell<u32>`-შია; ტიპები ნიშნულია როგორც არც `Send` და არც `Sync`。

`LocalBuf`-ს სამი შესტოვების მეთოდი აქვს: 23 ბაითზე ნაკლები (`INLINE_CAP`) მოცულობის მონაცემები მნიშვნელობის შიგნით ინახება; სტატიკური მონაცემები `&'static [u8]`-ს ეყრდენილობს; უფრო დიდი მოცულობის მონაცემები გაზიარებულ ბლოკებში იდება. გაზიარებულ ბლოკებს ორი ტიპის სათაური აქვთ: ჩვეულებრივი ბლოკი 16 ბაითიან `RcShared`-ს და მონაცემებს ერთსა და იმავე ალოკაციაში ათავსებს, დამოუკიდებელი სათაური `DetachedShared` კი ცალკე ალოკაციაშია და ზუსტი ზომის უსახელო ბლოკის მიმართულებას შეიცავს. მხოლოდ `LocalBuf`-ს აკმაყოფილებს `Clone`: ინლაინური მონაცემები ბაით-ბაით კოპირდება, სტატიკური მონაცემები გაზიარებულია, გაზიარებულ ბლოკში კი მითითებების რაოდენობა ერთით იზრდება.

- `new` / `from_static`: ცარიელი მნიშვნელობა გამოყოფას არ აკეთებს; სტატიკური მტვირთავი კოპირდენს არ იზიარებს。
- `copy_from_slice`: მონაცემები ინლაინური მნიშვნელობაში ან ჩვეულებრივ გაზიარებულ ბლოკში კოპირდება.
- `from_vec`: `INLINE_CAP`-ზე ნაკლები მოცულობის მონაცემები ინლაინურად კოპირდება; უფრო დიდი მონაცემები პირდაპირ იღებენ `Vec`-ის ჰიპ-ალოკაციას, გარეშე კოპირებისა თუ ხელახლა ალოკაციის; ცარიელი ვექტორი ჩვეულებრივად კოპირდება და ჰიპ-ალოკაცია თავად ათავისუფლებს.
- `len` / `is_empty` / `as_slice`: ხილური ბაიტები。
- `slice`: ჩაშენებული მტვირთავი ახალ ჩაშენებულ მნიშვნელობაში კოპირდება; სტატიკური და ჯამური ბლოკები ნულოვანი კოპირებით იზიარდებიან; ჯამურ ბლოკში ჯერ რაოდენობა ერთით იზრდება, შემდეგ მითითება წინ გადაინაცვლებს。
- `split_to` / `split_off`: მიცემულ პოზიციაზე ხილური ბაიტები ორ ნაწილად იყოფა; ჯამურ ბლოკში მხოლოდ მითითება იზრდება და მითითება გადაინაცვლებს, ჩაშენებული მტვირთავი ადგილზე კოპირდება。
- `try_into_mut`: წარმატებულია მხოლოდ მაშინ, როცა მონაცემები ჩვეულებრივ გაზიარებულ ბლოკს ან დამოუკიდებელ სათაურის ბლოკს წარმოადგენს და `ref_cnt == 1`; ინლაინური, სტატიკური, სხვა მფლობელების მქონე და რეზერვიდან მიღებული ბლოკები უცვლელად რმდება. დამოუკიდებელ სათაურის ბლოკს ერთდროულად ვაღდება სათაური და აღდგა უსახელო, წერადი ბუფერად, საწყისი ბაზის მისამართისა და მოცულობის მიხედვით. წარმატების შემთხვევაში, როცა `len > 0`, `ptr`-დან ბლოკის ბოლომდე წერადია; `len == 0`-ისთვის წინსაკრები პირდაპირ დაბრუნდება.

`LocalBuf`-ის `IoBuf::into_raw` არაცარიელი ჩაშენებული მტვირთავი ჯერ ჯამურ ბლოკში ამაღლდება, ამიტომ ტოკენის აყენება ბირთვში გადაცემული მისამართის არასწორადებას არ ქმნის; ცარიელი ჩაშენებული ნულოვანი სიგრძის აფარულ მისამართს ბრუნვება。ტოკენი `LocalRaw` მთლიანად ხსნის საწყის მნიშვნელობას; `from_raw` პირდაპირ სტეხს。

`LocalBufMut`-ს არა აქვს ინლაინური გზა და არ აკმაყოფილებს `Clone`-ს: `with_cap`, როცა `cap > 0`, პირდაპირ ალუკაციას ზუსტად `cap` ბაითიან უსახელო ბლოკს, სხვა სათაურის გარეშე, ამიტომ 4 KiB მოთხოვნა ზუსტად ეხება ალოკატორის 4 KiB ზომის კლასს; `cap == 0`-ის შემთხვევაში, როგორც `new`-ში, ალოკაცია არ ხდება. ექსკლუზიური განაგება უსახელო ბლოკს პირდაპირ ათავისუფლებს.

- `len` / `cap` / `is_empty` / `remaining_mut`: ხილური სიგრძე, ტევრადობა, ცარილობის შემოწმება და დარჩენილი ჩაწერადი მხარე。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ხილური ბაიტების წაკითხვა-ჩაწერა და სიგრძის მორიგება; `set_len` არის `unsafe`。
- `clear`: ყველა ბაითს მალავს და, როცა ერთადერთი მფლობელია, ბლოკის თავში გათავისუფლებულ წინსაკრებს მოცულობაში მიათვლებს; დამოუკიდებელ სათაურის ბლოკს ერთდროულად ვაღდება სათაური და აღდგა უსახელო მდგომარეობაში.
- `reserve`: დარჩენილი მოცულობა საკმარისია — ალოკაცია არ ხდება; ერთადერთი მფლობელია და მთელი ბლოკი მადებიარა — წინსაკრები ბლოკის თავში გადატანილი და დაბრუნებული; სხვა შემთხვევაში ალუკაცია მინიბს ახალ უსახელო ბლოკს, მოცულობა იქნება `len + additional`, `GROW_MIN` (64) და ძველი მოცულობის ორმაგი სამიდან მაქსიმუმი, შემდეგ წინსაკრები კოპირდება.
- `put_slice` / `put_u8`: ჯერ ადგილს უზრუნველყოფს, შემდეგ დამატებას ახდენს。
- `split_to_frozen` / `freeze`: პირველი `at` ბაითი ან მთელი მონაკვეთი გაიქვსება მარტო წაკითხვად `LocalBuf`-ად, ცვლად მნიშვნელობასა და მის საზღვარებთან ერთსა და იმავე ბლოკს იზიარებს, დიაპაზონები კი არ იღლადებიან; უსახელო ბლოკი პირველი გაზიარებისას ჯერ მიიღებს დამოუკიდებელ სათაურს, `freeze` კი `INLINE_CAP`-ზე ნაკლები მოცულობის მონაცემთა შემთხვევაში ინლაინურად კოპირებს და უსახელო ბლოკს ათავისუფლებს.

`LocalMutRaw` ბირთვში გადაცემული ტოკენია; `LocalBufMut`-ის `into_raw` მის ხილულ წინა ნაწილს აბარებს, `into_raw_mut` კი მთლიან ტევრადობას。

### გვერდ-ბლოკების პული

`SizeClass` ხუთფენიანი ბლოკის ზომაა; `CLASS_CNT` 5-ია。

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` შესაბამისად 1, 2, 4, 16 და 64 KB-ია。
- `block_per_arena`: პირველი სამი ფენა არენაზე 64 ბლოკს შეიცავს, `K16` — 32, `K64` — 16。
- `arena_byte_len`: ბლოკის ზომა გამრავლებული ბლოკების რაოდენობაზე; ყოველთვის 4 KB-ის მთლიანი კოეფიციენტია。
- `for_size`: საზომის შეცვლაზე მცირესა შეძლებული ფენა; ნული ან 64 KB-ზე მეტი `None`-ს ბრუნვებს。

`PoolCfg` დაბრუნების სტრატეგიას აღწერს; `new` ნაგულისხმევად არენებს არ ინახავს, დაბრუნება ორი უწყვეტი თავისუფალი ბიჯის შემდეგ ხდება。

- `with_min_keep_arena` / `min_keep_arena`: თითოეული ფენის თავისუფალ მდგომარეობაში მინიმალურად ინახავდი არენების რაოდენობა。
- `with_idle_tick_min` / `idle_tick_min`: რამდენი უწყვეტი თავისუფალი ბიჯი სჭირდება დაბრუნების დაშვებამდე。

`BufPool` ერთ ბირთვში ხუთი სტატის საგამოქმედი ზონა აქვს, თითოეული საგამოქმედი ზონა პირდაპირ ბირთვიდან გამაპირებულია, ბლოკების მდგომარეობა `u64` ბიტურ სურათშია შეუმდბარი: პირველი 64 საგამოქმედი ზონის ხელმისაწვდომობის ბიტები ინლაინურად ტყავზეა, მეტი კი დამატებით ბიტურ სურათშია. განაწილება და დაბრუნება ინლაინური ცხელი გზებია; დაბრუნებისას მხოლოდ მაშინ იწერება ხელმისაწვდომობის ბიტი, როცა საგამოქმედი ზონა სრულად დასავსე მდგომარეობიდან თავისუფალი ბლოკების მქონემდე იცვლება, სხვა შემთხვევაში ბიტური სურათი არ შეეხება. ტყავის მდგომარეობა `UnsafeCell`-შია, თითოეული ოპერაცია იმავე გამოძახებაში მხოლოდ ერთხელ იღებს ექსკლუზიურ დაბადობას და立უველად დასრულებს, მადარცევს დამავადობის კონფლიქტს და `RefCell`-ის რუნტაიმის შემოწმებას არ შეუძნა; `handle_cnt` სტრუქტურის პირველ ველშია, `Rc`-ის მითითებების მრიცხვასა და პირველი ტყავის ცხელ ველებს პირველ კაშის ზოლს იზიარებს, დაბრუნების გზა ჯერ მას წვრთმის და შემდეგ გადაწყვეტს, შეეხება თუ არ თავისუფალი მდგომარეობა.

- `new` / `with_cfg` / `cfg`: პულის შექმნასა და სტრატეგიის კითხვა ან დაყენება。
- `alloc` / `alloc_for`: საცხოვრებო ბლოკის გამოტანა მინიშნებული ფენის ან მცირესა შეძლებული ზომისთვის; მეორე ნულისა და ზედმეტად დიდი ზომისთვის `None`-ს ბრუნვება。
- `trim_idle_rss`: მიიღებს მონოტონურ ნანოწამის ჩითვლას, მთლიანი ექსპონენციალური წონის გასაშვები საშუალოთი მაღალი წყლის ნიშნის შეფასებას, თავისუფალი არენების განუკავიერებას ან მუდმივი გვერდების ადგილზე განუკარგავას, დაბრუნებული რაოდენობას ბრუნვება。
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: აქტიური ბლოკები, მობილიზებული არენები და მობილიზებული ბაიტების რაოდენობა。
- კლონირება მხოლოდ ხელსაწოთა რაოდენობას ზრდის; ბოლო ხელსაწოს გათავისდებაზე, სრულიად თავისუფალი არენები აუცილებლად განუკავიერდება, ხოლო დაკავებული არენები ბოლო ბლოკის დაბრუნებისას ავტომატურად თავისუფლდება。
- `ReclaimHook`-ს ახორციელებს; `on_reclaim` `trim_idle_rss`-ზე გადასცემს。

`PooledBuf` გამოტანილი ჩაწერადი ბლოკია; გაზავება, გაყინვა ან ტოკენის გათავისდება ბლოკს არენაში ბრუნვება。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ხილური სიგრძე, ბლოკის ზომა, ფენა და სიგრძის მორიგება。
- `as_slice` / `as_mut_slice` / `set_len`: ხილური ბაიტები და `unsafe` სიგრძის მორიგება。
- `freeze`: ხილურ ბაიტებს `LocalBuf`-ად იყინება, სათავში პირადი გათავისდების დაბრუნება მქონე ბლოკის სათავი იყენება; მაშინაც კი, თუ პულის ყველა ხელსაწო გათავისდება, ბოლო ხედის გაზავებისას ბლოკი სწორ არენაში ბრუნდება; ცარიელი მნიშვნელობა პირდაპირ ბრუნდება。
- `IoBuf`-ს, `IoBufMut`-ს და `SetLen`-ს ახორციელებს; ტოკენი `PooledRaw` მთლიან ბლოკს უдержებს。

### კომბინატორები

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` და `WriteAtRentExt` ყველა შესაბამის ნაკადზე ავტომატურად ხორციელდება, მუხლად `impl Future`-ს ბრუნვება, აპარატულ-მუხლად შეფარვით。

- `read_exact`: `0..buf_cap()` დავსებას აწარმოებს; პირველი ციკლი ბუფერს ნაკადში პირდაპირ ატოებს, `Slice`-ის გარეშე, დავსების შემთხვევაში立უველად დაბრუნდება, მხოლოდ ნაწილობრივი წიგნობა ან `Interrupted` გადააქვს განგრების ციკლში; ნულოვანი მოცულობა პირდაპირ წარმატებულია, `u32::MAX`-ის გადაწემა წარმოსაჩენად უარდება; წყარის გადინაგული გასრულება `UnexpectedEof`-ს აქვს, ნაკადის ბუფერის მცირება კი `InvalidData`-ს.
- `write_all`: მთელ დასრულებულ წინსაკრებს წერს; პირველი ციკლი ასევე პირდაპირ ატოებს ბუფერს, ერთხელ გაწერის შემდეგ立უველად დაბრუნდება; მიღმელის სვრიბა ერთი ბაითის `WriteZero` აქვს.
- `write_vec_all`: `total_len`-ის მიხედვით მთლიან ვექტორს წერს; ნაწილობრივი ჩაწერის შემდეგ შიდა კურსორი მიღებული ბაიტები ჰფარავს, შემდეგი მარაგი სწორ პოზიციიდან გაგრძელდება。
- `read_exact_at`: `&self`-ით `off`-დან უწყვეტი პოზიციაზე წაკითხვას ახდენს, ცხრილი პროგრესს სწრაფავს; ცხრილების ჯამის `u64`-ის გადახტომას `BufError::OffsetOverflow` აბრუნებს。
- `write_all_at`: `&mut self`-ით ექსკლუზიური პოზიციაზე ჩაწერას ახდენს, იგივე ხელსაწოზე ჩაწერების გადაკვეთის თავიდან აცილებით。

თითოეული მეთოდის შეცდომისას ბუფერი შეცდომასთან ერთად ბრუნდება。

### მართვითი კოპირება

`copy_managed` და `copy_managed_pooled` მართვითი რიდერის ყოველგვარ გამოტანილ სარკმელს მწერის მხარეს წერს: სარკმელი ჯერ სატრანზიტოში კოპირდება, შემდეგ `consume`-ით მოცილება, და მერე ჩაწერა მიმდინარეობს; ამიტომ ჩაწერა რიდერის რგოლურ ბუფერს არ იყენებს。

- `copy_managed`: პირველი რღვა განსაზღვრული 64 KB უსახელო `LocalBufMut` ქმნის დროებითად, შემდგომ რღვებში `clear`-ის შემდეგ `put_slice`-ს ახორციელებს.
- `copy_managed_pooled`: პირველ მარაგში სარკმლის ზომის მიხედვით პულიდან მცირესა შეძლებულ ბლოკს იღებს; სარკმლის ზრდისას მაქსიმუმ `K64`-მდე მატულობს, ყველა ფენის გადახტომა `InvalidInput`-ს აბრუნებს; სატრანზიტო ბლოკი პულიდანაა, ფრთქობის ან შეწყვეტისას პირდაპირ ბრუნდება。
- ორვე მწერის მხარის მიღებული ბაიტების ჯამს ბრუნვებს; `u64`-ის გადახტომა `InvalidData`-ს აბრუნებს。

ორივეს სხვაობა მხოლოდ სატრანზიტოს წყაროშია: პირველი თვითონ სტეიკის ბლოკს ქმნის, მეორე კი პულის ბლოკებს ხელახლა იყენებს。

### არჩევითი ბაიტის ხელსაწოები

არჩევითი `bytes` დეპენდენციის ჩართვისას, `ByteBuf` უცვლელ `Bytes`-ს ფარავს, `ByteBufMut` კი `BytesMut`-ს; ორივე `#[repr(transparent)]`-ია。

- `ByteBuf`: `new`, `into_inner`, `as_inner`, `Bytes`-თან ორმხრივი გადაქცევა; `IoBuf`-ს ახორციელებს, ტოკენი თავად `Bytes`-ია。
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`-ს, `IoBufMut`-ს და `SetLen`-ს ახორციელებს, ჩაწერადი მისამართი მთლიან ტევრადობას ფარავს。

### შეცდომები

`BufError`-ს სამი ვარიანტი აქვს: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` და `OffsetOverflow { off, delta }`; `io::Error`-ში გადაქცევისას ყველა ერთიანი `InvalidInput`-ზე არსება。
