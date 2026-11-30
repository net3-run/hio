[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio-এর অ্যাসিঙ্ক্রোনাস ফাইল সিস্টেম লেয়ার।

একবার খোলার, এক জোড়া ফিক্সড-পয়েন্ট ট্রান্সফারের এবং এক সেট ফ্রি অপারেশনের মাধ্যমে এটি স্টোরেজ ইঞ্জিনের ডিস্কের প্রতিটি চাহিদা পূরণ করে: অফসেট-ভিত্তিক পড়া-লিখা, তিন-স্তরের টিকেয়সি, স্পেস রিজার্ভেশন, ক্যাশ হিন্ট, ডিরেক্টরি তৈরি, রি-নেম ও তালিকা।

পুরো ইন্টারফেসে কোনো ওএস কন্ডিশনাল কম্পাইলেশন নেই; একই কল ইন-মেমোরি সিমুলেশন চালানোর পাশাপাশি kqueue, io_uring এবং IOCP ব্যাকএন্ডও চালিয়ে দিতে পারে।

খোলার অপশন কোনো একটা ড্রাইভারে বাঁধাই থাকে এবং সরাসরি `File` রিটার্ন করে। `File` ফিক্সড-পয়েন্ট রেন্টাল ট্রিট প্রকাশ করে, ফলে জেনেরিক হেল্পারে নির্দিষ্ট ড্রাইভার টাইপ উল্লেখ করার দরকার হয় না।

`DirectBufWriter` যেকোনো দৈর্ঘ্যের ছোট স্লিচকে পুরো সেক্টরে মিলিয়ে নেয়, যে ফাইলটি নন-বুফার্ড মোডে খোলা আছে সেটিতে লেখে। `FileBufReader` ও `FileBufWriter` প্রতিবার শুধু একটা ব্লকই বুফার পুল থেকে খেঁজায়; হ্যান্ডেল নিষ্ক্রিয় থাকলে আর বুফার দখল করে না।

`send_file` কেবল ফাইল ও সকেট দুটি একই ড্রাইভারের অধীন থাকলেই কার্নেল ট্রান্সফার শুরু করে; `send_file_fallback` sendfile-বিহীন ব্যাকএন্ডের জন্য পুক করা মধ্যস্বত্বায়িত ট্রান্সফার প্রদান করে।

সব পথ প্যারামিটারের নিজস্ব ইনডিপেন্ডেন্ট লাইফসাইকেল আছে। স্বল্প-জীবনকালীন লোকাল পথ সরাসরি যেকোনো অপারেশনে দেওয়া যায়, ড্রাইভারের ভোরো প্রসারিত করতে হয় না।

## মূল বৈশিষ্ট্য

- ড্রাইভারই কনটেক্সট: `OpenOpt::new(driver)` ড্রাইভার মনে রাখে, `open` সরাসরি `File` রিটার্ন করে; `File` একসাথে `AsyncReadAtRent`, `AsyncWriteAtRent` ও `AsDriverFile` প্রকাশ করে — অফসেট-ভিত্তিক পড়ায় কার্সর অগ্রগত হয় না, একাধিক পাঠক একই হ্যান্ডেল ভাগ করতে পারে।
- তিন-স্তরের সিঙ্ক: `sync_data` শুধু ডেটা ফ্ল্যাশ করে, `sync_barrier` মেটাডেটাসহ ডিসকে লেখে, `sync_all` ডিভাইস রাইট ক্যাশের পর পর্যন্ত যায় (macOS-এ এটি `F_FULLFSYNC`)।
- সেক্টর স্বয়ংক্রিয় সংযোগ: `DirectBufWriter` আভ্যন্তরীণভাবে একটি সেক্টর-অ্যালাইনড বুফার রাখে; পুরো সেক্টর পূর্ণ হলেই তাৎক্ষণিক ডিসকে লেখে, `flush`-এ `FlushMode` অনুসারে শেষ চাঁদা পূরণ করে — সীরা প্যাডিং, অথবা মূল সেক্টরটি পড়ে ফেরত এনে তার শেষের বাইট সংরক্ষণ। হট পাথ-এ কোনো হিপ অ্যালোকেশন নেই।
- পুকড স্ট্রিমিং পড়া-লিখা: `FileBufReader` ও `FileBufWriter` [BufPool](https://docs.rs/hio_buf)-এ থেকে প্রয়োজনমতো ব্লক খেঁজায়; খালি হয়েই বুফার ফেরত দেয়, অবিরত হ্যান্ডেল মেমোরি দখল করে না।
- জোড়া-নির্ভরতা-বিহীন জিরো-কপি: `send_file` শুধু `SendFileDriver`, `AsDriverFile` ও `AsDriverSock`-এর বিকল্প ধরে রাখে; প্রথমে ফাইল ও সকেট একই ড্রাইভার থেকে আসছে কি না যাচাই করে, তারপর ব্যাকএন্ডে `sendfile`, `SPLICE` বা `TransmitFile` চালু করে; ফলে এই প্যাকেজ কোনো নেটওয়ার্ক প্রোটোকল প্যাকেজের ওপর নির্ভরশীল নয়।
- হ্যান্ডেল রৈখিক মালিকানা: `close` হ্যান্ডেল গ্রহণ করে এবং ড্রাইভারের অ্যাসিঙ্ক্রোনাস বন্ধের অপেক্ষা করে; ডিষ্ট্রাক্টর কলিং থ্রেডে `file_drop`-এর মাধ্যমে সিঙ্ক্রোনাসভাবে হ্যান্ডেল মুক্ত করে, শূন্য অ্যালাকেশন, এবং এক্সিকিউটর-এর ওপর নির্ভরশীল নয়।

## মডিউল কাঠামো

- `src/error.rs`: `FsError`-এর `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` ব্রাঞ্চ, `Result` এলিয়েস ও `std::io::Error`-এ রূপান্তর।
- `src/opt.rs`: `OpenOpt` চেইনড বিল্ডার — পড়া-লিখা, তৈরি, এক্সক্লুসিভ তৈরি, ট্রাঙ্কেট, অ্যাপেন্ড, ডায়েরেক্ট রাইট, ক্যাশ-বিহীন ও পারমিশন বিট কভার করে।
- `src/file.rs`: `File`-এর খোলা, ফিক্সড-পয়েন্ট ট্রান্সফার, ফিল পড়া ও ড্রেইন লিখা, সিঙ্ক, ট্রাঙ্কেট, রিজার্ভেশন, হিন্ট, মেটাডেটা ও বন্ধ করা।
- `src/op.rs`: পুরো ফাইল পড়া-লিখা ও ডিরেক্টরি ব্যবস্থাপনার ফ্রি ফাংশন, ড্রাইভার ও পথ গ্রহণ করে।
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ও `FileBufWriter`।
- `src/send_file.rs`: `send_file` ও `send_file_fallback`।
- `examples/fs_direct.rs`: নন-বুফার্ড মোডে অসম খণ্ড লিখে তারপর পুকড রিডার দিয়ে পড়ে ফেরত যাচাই করার সম্পূর্ণ প্রদর্শন।

## ব্যবহারের উদাহরণ

নিচের সম্পূর্ণ চালনযোগ্য উদাহরণটি `examples/fs_direct.rs`-এর সাথে মিলে যায়:

```rust
//! Writes odd-sized chunks to an unbuffered file through the sector-aligned
//! writer, then reads them back through a pooled reader.
//!
//! The mock backend keeps the whole example in memory, so it runs everywhere
//! without touching a real descriptor. Every future is driven by the tiny loop
//! below, which needs no executor crate.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Sizes of the chunks handed to the writer, none of them sector aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory the example writes into.
const DIR: &str = "/demo";

/// Drives `fut` to completion by polling it between loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // The mock refuses unbuffered opens until the backend claims support.
  driver.set_direct_supported(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Chunks of any length, streamed into whole sectors.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Trims the zero padding of the last sector back to the logical length.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Reading back through one pooled block at a time returns exactly those bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## ইন্টারফেস

### খোলা

`OpenOpt`-এর প্রতিটি পদ্ধতি বিল্ডার কনজিউম করে আবার বিল্ডারই রিটার্ন করে; `open` বিল্ডার ভোর করে খোলা সম্পন্ন করে। `direct(true)` চায় ব্যাকএন্ডে নেটিভভাবে নন-বুফার্ড ট্রান্সফার চালু রাখা; ডিভাইস মেনে না নিলে খোলা সরাসরি ব্যর্থ হয়, চুপচাপ পজ ক্যাশে ফিরে যায় না — ফলে কলারের ডিজি-এসকেলিং ব্রাঞ্চ সবসময় পৌঁছানো যায়।

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` নিচের `hio_trait::OpenOpt` বের করে, `driver` বাঁধাই ড্রাইভার বের করে।

### ফিক্সড-পয়েন্ট ট্রান্সফার ও স্টোরেজ গভর্নেন্স

`File::read_at` ও `write_at` প্রত্যেকে একটি ট্রান্সফার শুরু করে, প্রকৃত বাইট সংখ্যা ও বুফার রিটার্ন করে। `read_exact_at` ও `write_all_at` আভ্যন্তরীণভাবে লুপ চালায়; প্রতিবার শুধু অসম্পন্ন অংশটি একই বুফারের ভিউতে দেয়, সম্পূর্ণ প্রক্রিয়ায় বাইট কপি হয় না।

`sync_data`, `sync_barrier`, `sync_all` তিন স্তরের স্থায়িত্বের সাথে মিলে যায়; `set_len` কাটাকাটি বা প্রসারণ করে, `allocate` ফাইল বৃদ্ধি না করে জায়গা সংরক্ষণ করে, `advise` এক্সেস প্যাটার্নের ইঙ্গিত দেয়, `stat` মেটাডেটা পড়ে, `close` হ্যান্ডেল গ্রহণ করে এবং মুক্তির অপেক্ষা করে; ডিষ্ট্রাক্টর `file_drop`-এর মাধ্যমে সিঙ্ক্রোনাসভাবে ফেরত দেয়, দুটি পথই ডেস্ক্রিপ্টর লিক করে না।

`File::open` রিড-অনলি মোডে খোলে, `File::create` লেখে ও ট্রাঙ্কেট করে, `File::from_raw` ব্যাকএন্ডের ইতিমধ্যে খোলা হ্যান্ডেল গ্রহণ করে।

### সেক্টর লিখা

`DirectBufWriter::new` ৪KB সেক্টর ব্যবহার করে; `with_sector` ৪KB-এর কম নয় এমন যেকোনো ২-এর ঘাত গ্রহণ করে, অবৈধ মান `FsError::InvalidSectorSize` রিটার্ন করে।

`write` যেকোনো দৈর্ঘ্যের স্লিচ গ্রহণ করে; পুরো সেক্টর পূর্ণ হলেই ডিসকে লেখে। `flush` শেষ চাঁদা পূরণ করে, তারপরও লিখা চালিয়ে যাওয়া যায়; `close` পূরণ, প্রয়োজনে লেখা দৈর্ঘ্যে ট্রাঙ্কেট ও বন্ধ করে। লেখা ব্যর্থ হলে সেই সেক্টর আভ্যন্তরীণভাবে পুরোনো থাকে; পরের `write` বা `flush` প্রথমে পুনরায় চেষ্টা করে, কলারের পক্ষে পুনরায় সাবমিট করার দরকার হয় না।

`flush_mode` পূরণের পদ্ধতি নির্ধারণ করে: `FlushMode::ZeroPad` শুধু সীরা প্যাড করে, `FlushMode::ReadModifyWrite` প্রথমে মূল সেক্টর পড়ে ফেরত এনে লজিক্যাল শেষের পরের সংরক্ষিত বাইট রেখে দেয়। `sync_on_flush` প্রতিটি ডিস্ক লেখাকে ডিভাইস রাইট ক্যাশ পর্যন্ত পৌঁছাতে বাধ্য করে। `exact_len` ফাইলের দৈর্ঘ্যকে লজিক্যাল লেখার দৈর্ঘ্যের সমান রাখে — শুধু সীরা প্যাডিং-এ কার্যকর, কারণ পড়া-মার্জ-লেখা মূলত সেক্টরের শেষের অংশ সংরক্ষণের জন্যই।

### পুকড স্ট্রিমিং পড়া-লিখা

`FileBufReader::new` ৬৪KB ব্লক ব্যবহার করে; `with_class` `SizeClass` নির্ধারণ করে। `fill_buf` বর্তমান উইন্ডো খেঁজায়, `consume` প্রিফিক্স ফেরত দেয়, `read` ও `read_exact` সরাসরি কলারের স্লিচে কপি করে। উইন্ডো খালি হলেই বুফার ফেরত যায়; `release_idle` পড়া-সম্পন্ন না হওয়া উইন্ডোও বুফার পুলে ফেরত দেয় এবং ফাইল অফসেট unreaded বাইটে ফিরিয়ে দেয়, পরের পড়ায় সেগুলো আবার পাওয়া যাবে।

`FileBufWriter::new` ও `with_class` ব্যবহার একই। `write_all` বাইটগুলো পুল ব্লকে সংরক্ষণ করে; পুরো ব্লক পূর্ণ হলেই কমিট করে। `flush` অবশিষ্ট বাইট কমিট করে ও বুফার ফেরত দেয়। শর্ট রিড থাকা অফসেট থেকে পড়া চালিয়ে যায়; `Interrupted` আভ্যন্তরীণভাবে রিট্রাই হয়, বুফার ব্লক আবার খেঁজা হয় না।

নন-বুফার্ড ফাইলের সাথে `DirectBufWriter` ব্যবহার করুন: পুকড রাইটার `flush`-এ সেক্টরের চেয়ে কম দৈর্ঘ্য কমিট করতে পারে।

### জিরো-কপি ফাইল ট্রান্সফার

`send_file` `AsDriverFile` ও `AsDriverSock` গ্রহণ করে; দুটি একই ড্রাইভারের অধীন কিনা যাচাই করে, তারপর লুপে কার্নেল ট্রান্সফার শুরু করে — চাওয়া দৈর্ঘ্য পৌঁছানো বা ফাইলের শেষ পর্যন্ত, প্রকৃত ট্রান্সফারকৃত বাইট সংখ্যা রিটার্ন করে।

`send_file_fallback` শুধু `AsyncWriteRent`-এর ট্রান্সফারের জন্য: ৬৪KB ব্লক বুফার পুল থেকে খেঁজায়, পড়া মাত্র লেখে, প্রতিটি কমিটের পর ব্লক ফেরত যায়। প্রতিটি পড়ার লেখার সীমা চাওয়া রেঞ্জের মধ্যে সংকুচিত হয়; ড্রাইভার রেঞ্জের বাইরে পড়ে না।

### ফ্রি অপারেশন

`read` পুরো ফাইল পড়ে আনে, `write` পুরো ফাইল কভার করে, `metadata` পথের মেটাডেটা পড়ে; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ও `read_dir` একই নামের ডিরেক্টরি অপারেশনের প্রতিনিধি, `list_file_li` শুধু ডিরেক্টরির নিচের নিয়মকানুন ফাইলের নামগুলো রিটার্ন করে।
