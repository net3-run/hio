[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio-ის ასინქრონი ფაილური სისტემის ფენა.

ერთი გახსნით, წყვილი ფიქსირებული გადაცემითა და თავისუფალი ოპერაციების სრული ჯგუფით ის გარს აწერს სტორაჟის მამძერის ყველა მოთხოვნას დისკის მიმართ: წაკითხვა-დაწერა ამოწოლით, სამფეხიანი გადამტვირთვლობა, სივრცის წინასწარი გამოყოფა, კეშის გაფრთხილება, კატალოგის შექმნა, გადარქმევა და სია.

მთელ ინტერფეისში ოპერაციული სისტემის პირობითი კომპილაცია არ არის; ერთი და იგივე მოუწოდება მართავს როგორც მეხსიერის სიმულაციას, ასევე kqueue, io_uring და IOCP ბექენდებს.

გახსნის პარამეტრები მუშტდება კონკრეტულ მამძერზე და პირდაპირ `File`-ს დაბრუნავს. `File` ახორციელებს ფიქსირებული ლეზინგის trait-ებს, რათა საერთო ხელშემკლებლებმა კონკრეტული მამძერის ტიპი არ ჩამოთვალონ.

`DirectBufWriter` ნებისმიერი სიგრძის მცირე slice-ს სრულ სექტორად აწყობს და წერს არაბუფერულ რეჟიმით გახსნილ ფაილში. `FileBufReader` და `FileBufWriter` ყოველთვის მხოლოდ ერთ ბლოკს ითხოვს ბუფერის სრდიდან; handle პაუზის დროს ბუფერს აღარ მჭიდრობს.

`send_file` ბირთვულ გადაცემას მხოლოდ მაშინ იწყებს, როდესაც ფაილი და სოკეტი ერთ მამძერს ეკუთვნით; `send_file_fallback` sendfile-ის გარეშე ბექენდებს სრდიან შუალედს ათხოვებს.

ყველა მისამართის პარამეტრს საკუთარი ციკლური ცხოვრება აქვს. მოკლე ცხოვრების ლოკალური მისამართი პირდაპირ ნებისმიერ ოპერაციაზე გადაეცემა, მამძერის გამოყენების გაგრძელება აუცილებელი არ არის.

## მთავარი მახასიათებლები

- მამძერი კონტექსტია: `OpenOpt::new(driver)` მამძერს ახსოვს, `open` პირდაპირ `File`-ს დაბრუნავს; `File` ერთდროულად ახორციელებს `AsyncReadAtRent`-ს, `AsyncWriteAtRent`-ს და `AsDriverFile`-ს, ამოწოლით წაკითხვა კურსორს არ აწევს, რამდენიმე მკითხველი ერთ handle-ს იზიარებს.
- სამფეხიანი სინქრონიზაცია: `sync_data` მხოლოდ მონაცემებს ამტვერავს, `sync_barrier` მეტამონაცემებით ერთად დისკზე წერს, `sync_all` მოწყობილობის წერის კეშის მიღმა მიდის (macOS-ზე ეს `F_FULLFSYNC`-ია).
- სექტორის ავტომატური აწყობა: `DirectBufWriter` შიდად ინახავს სექტორისთანაბრად გასწორებულ ბუფერს; სრული სექტორის შევსებისას მყისიერად დისკზე წერს, `flush` დროს `FlushMode`-ის მიხედვით ბოლო ბლოკს ავსებს — ნულებით შევსება ან თავდაპირველი სექტორის ხელახლა წაკითხვით ბოლო ბაიტების შენახვით. ცხელ მარშრუტზე გამოყოფა არ არის.
- სრდიანი სტრიმული წაკითხვა-დაწერა: `FileBufReader` და `FileBufWriter` [BufPool](https://docs.rs/hio_buf)-დან საჭიროებისამებრ ბლოკებს ითხოვენ; დაცარიელებისთანავე ბრუნავენ, დამუხტული handle მეხსიერას არ იკავებს.
- ნულოვანი გადმოწერა გარე კავშირების გარეშე: `send_file` მხოლოდ `SendFileDriver`-ს, `AsDriverFile`-ს და `AsDriverSock`-ს მოითხოვს, ჯერ შემოწმებს, რომ ფაილი და სოკეტი ერთ მამძერს ეკუთვნით, შემდეგ ბექენდს უცხადებს `sendfile`-ის, `SPLICE`-ის ან `TransmitFile`-ის გასაშვებად; შესაბამისად, ეს პაკეტი არცერთ ქსელური პროტოკოლის პაკეტზე არ არის დასახარჯული.
- მიმაგრების ხაზოვანი მფლობელობა: `close` ითვნებს მიმაგრებას და ელოდება მოწოდებით ასინქრონულ დახურვას; დისტრუქცია კი `file_drop`-ის მეშვეობით სინქრონულად ათავისუფლებს მიმაგრებას მოწონების ხაზში, ალოკაციის გარეშე და არ არის დამოკიდებული ექსეკუტორზე.

## მოდულის სტრუქტურა

- `src/error.rs`: `FsError`-ის `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` გაშლილები, `Result`-ის ფსევდონიმი და `std::io::Error`-ზე გარდაქმნა.
- `src/opt.rs`: `OpenOpt`-ის ზეგდამოკიდებული აგებელი, რომელიც სრულად ხურავს წაკითხვა-დაწერას, შექმნას, ექსკლუზიურ შექმნას, მოკვეთვას, დამატებას, პირდაპირ წერას, კეშის გარეშე მუშაობას და უფლებების ბიტებს.
- `src/file.rs`: `File`-ის გახსნა, ფიქსირებული გადაცემა, შევსების წაკითხვა და ცარიელების დაწერა, სინქრონიზაცია, მოკვეთვა, წინასწარი გამოყოფა, გაფრთხილება, მეტამონაცემები და დახურვა.
- `src/op.rs`: მთლიანი ფაილის წაკითხვა-დაწერისა და კატალოგის მართვის თავისუფალი ფუნქციები, რომლებიც მამძერსა და მისამართს იღებენ.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` და `FileBufWriter`.
- `src/send_file.rs`: `send_file` და `send_file_fallback`.
- `examples/fs_direct.rs`: სრული დემონსტრაცია — არაბუფერული წერა კენტ ნაწილობით, შემდეგ სრდიანი მკითხველით ხელახლა წაკითხვა და ვალიდაცია.

## გამოყენების მაგალითი

ქვემოთ მოცემული სრული გასაშვები მაგალიტი `examples/fs_direct.rs`-ს შეესაბამება:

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

## ინტერფეისი

### გახსნა

`OpenOpt`-ის თითოეული მეთოდი აგებელს ამხარჯავს და დაბრუნავს, `open` აგებლის თანხმობით გახსნას ახორციელებს. `direct(true)` ბექენდს ავალა, მუხტულად არაბუფერული გადაცემა ჩართოს; როცა მოწყობილობა საჭიროს არ იძლევა, გახსნა პირდაპირ ვარდება და არა მბნელად გვერდს ექვთის კეშზე გადადის; მწოდენლის გადართვის გაშლა შესაბამისად ყოველთვის მისაღწეა.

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

`raw_opt` ძირითადი `hio_trait::OpenOpt`-ს ამოიღებს, `driver` მიმჭვრეულ მამძერს.

### ფიქსირებული გადაცემა და სტორაჟის მართვა

`File::read_at` და `write_at` თითო გადაცემას იწყებენ და რეალურ ბაიტებსა და ბუფერს დაბრუნებენ. `read_exact_at` და `write_all_at` შიდა ციკლში მუშაობენ, ყოველჯერ მხოლოდ დაუამქვრად ნაწილს ერთსა და იმავე ბუფერის ხედს მიანიჭებენ, მთელი პროცესის მანძილზე ბაიტებს არ გადმოწერენ.

`sync_data`, `sync_barrier`, `sync_all` ემთხვევა სამი დონის პერსისტენციას; `set_len` ჭრის ან აფართოებს, `allocate` გამოყოფს სივრცეს ფაილის გაგრძელების გარეშე, `advise` ამბობს წვდომის რეჟიმზე, `stat` კითხულობს მეტამონაცემებს, `close` ითვნებს მიმაგრებას და ელოდება გამოყოფას; დისტრუქცია კი `file_drop`-ის მეშვეობით სინქრონულად აბრუნებს მას, და ორივე ტრაექტორია არ აყოფავს დესკრიპტორებს.

`File::open` მხოლოდ-წაკითხვით ღია, `File::create` წერას და მოკვეთვას, `File::from_raw` ბექენდის უკვე გახსნილ handle-ს აგროვებს.

### სექტორის დაწერა

`DirectBufWriter::new` 4KB სექტორს იყენებს, `with_sector` ნებისმიერ 2-ის ხარისხს 4KB-ზე მეტ ან ტოლს იღებს, აკანონი არასწორი მნიშვნელი `FsError::InvalidSectorSize`-ს დაბრუნავს.

`write` ნებისმიერი სიგრძის slice-ს იღებს; სრული სექტორის შევსებისას მყისიერად დისკზე წერს. `flush` ბოლო ბლოკს ავსებს, შემდეგ წერა განაგრძობა შესაძლებელია. `close` ავსებს, საჭიროებისამებრ დაწერილი სიგრძემდე მოკვეთავს და იხურება. წერის ვარდნისას სექტორი შიდად დარჩა, შემდეგი `write` ან `flush` ჯერ გადაამოწმებს, მწოდენლს ხელახლა მოწოდება არ სჭირდება.

`flush_mode` შევსების რეჟიმს აირჩევს: `FlushMode::ZeroPad` მხოლოდ ნულებით ავსებს, `FlushMode::ReadModifyWrite` ჯერ თავდაპირველ სექტორს ხელახლა წაიკითხავს და ლოგიკური ბოლოდან შემდეგ უკვე ჩაწერილ ბაიტებს შეინახავს. `sync_on_flush` ყოველ დისკზე წერას მოწყობილობის წერის კეშის მიღმა აგზავნის. `exact_len` ფაილის სიგრძე ლოგიკური წერის სიგრძეს უდრის, მხოლოდ ნულებით შევსებისას მოქმედებს — წაკითხვა-გამოხსნა-წერა სწორედ სექტორის ბოლოს შესანახად არის.

### სრდიანი სტრიმული წაკითხვა-დაწერა

`FileBufReader::new` 64KB ბლოკს იყენებს, `with_class` `SizeClass`-ს იცხადებს. `fill_buf` მიმდინარე სარკმელს ათხოვებს, `consume` წინა ნაწილს ბრუნავს, `read` და `read_exact` პირდაპირ მწოდენლის slice-ზე აკოპირებენ. სარკმლის დაცარიელებასთანავე ბუფერი ბრუნდება; `release_idle` დაცარიელებული სარკმელიც ბუფერის სრდიდან ბრუნავს და ფაილის ამოწოლს გაუკითხავ ბაიტებზე უკან წაათრიებს, შემდეგი წაკითხვა ისევ მათ დააჯერებს.

`FileBufWriter::new` და `with_class` იგივე გამოყენებით. `write_all` ბაიტებს სრდიან ბლოკში დროებით ინახავს; სრული შევსებისას მყისიერად წართქვამს. `flush` დარჩენილ ბაიტებს წართქვამს და ბუფერს ბრუნავს. მოკლე წაკითხვა გაჩერებულ ამოწოლიდან განაგრძობს, `Interrupted` შიდად გადაამოწმებს, ბუფერის ბლოკი ამის გამო ხელახლა არ ითხოვება.

არაბუფერული ფაილებთან `DirectBufWriter` გამოიყენეთ: სრდიანი წერის `flush` შესრულებისას შესაძლოა სექტორზე ნაკლები სიგრძე წართქვილი იქნას.

### ფაილის ნულოვანი გადმოწერის გადაცემა

`send_file` `AsDriverFile`-ს და `AsDriverSock`-ს იღებს; შემოწმების შემდეგ, რომ ორივე ერთ მამძერს ეკუთვნის, ციკლში ბირთვულ გადაცემას იწყებს, სანამ მოთხოვნილი სიგრძე მიაღწევს ან ფაილის ბოლოს შეგირებს, რეალურად გადაცემულ ბაიტებს დაბრუნებს.

`send_file_fallback` მხოლოდ `AsyncWriteRent`-ით მუშა გადაცემისთვის: 64KB-იან ბლოკებს ბუფერის სრდიდან ითხოვს, წაკითხულს მაშინვე წერს, ბლოკი ყოველ წართქმის შემდეგ ბრუნდება. ყოველი წაკითხვის წასაწერ დიაპაზონი მოთხოვის ინტერვალამდე აიწოვება, მამძერი ინტერვალის გარეთ არ წაიკითხავს.

### თავისუფალი ოპერაციები

`read` მთელ ფაილს წაიკითხავს, `write` მთელ ფაილს გადაწერს, `metadata` მისამართის მეტამონაცემებს წაიკითხავს, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` და `read_dir` შესაბამისი სახელობის კატალოგის ოპერაციებია, `list_file_li` მხოლოდ კატალოგში მყოფი ჩვეულებრივი ფაილების სახელებს დააბრუნებს.
