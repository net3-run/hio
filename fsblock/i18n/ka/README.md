# hio_fsblock

hio-ის ready-type backend-ის საერთო ბლოკირებელი ფაილის ძრავი, Linux-ის `epoll`-ისა და macOS-ის `kqueue`-ის მიერ გაზოგული: ლაზი დასაწყისი ერთი worker-ნაკადის disk pool, thread-შუა cancel-ზე უსაფრთხო ფაილის ხელწერა, და `FsDriver`-ისა და `FsExtDriver`-ის გენერალური იმპლემენტაცია.

ready-ციკლი პირდაპირ ვერ აქრობს ჩვეულებრივ ფაილებს, ამიტომ ყველა პოტენციურად ბლოკირებელი გამოძახება disk pool-ის worker-ნაკადს მიეცევა. ძრავის ერთ ადგილას შეკრების შემდეგ, ორივე backend მხოლოდ event loop-სა და ready-ტაბულას ინახავს და აღარ ინახავს ფაილთა სისტემის კოდის ცალ-ცალკე ასლს.

## ბირთვის მახასიათებლები

- ლაზი disk pool: `FsPool` მხოლოდ პირველი ფაილის ოპერაციისას ქმნის ერთადერთი worker-ნაკადს, სუფთა network-ციკლი disk-ნაკადსა და ring memory-ს არ იყენებს; `start_with_hook` worker-ნაკადის სტარტისას class-ის ან core-ის binding-ს საშუალებას იძლევა.
- drain-ის hook: `FsPool` ერთდროულად რეალიზავს `hio_posix::aux::AuxDrain`-სა და `hio_trait::AuxDrain`-ს, ready-ციკლი ნებისმიერი contract-ით ძინებამდე დასრულებულ იქმებს.
- ერთი cache-line ring slot: ბირთვი და worker-ნაკადი ორი 128 B-ში ამოწონილი single-producer/single-consumer ring-ით აკვიაფებენ zadgებს, `FsOp`, `SubJob` და `DoneJob` ყველა ერთ cache-line-შია შეზღუდული.
- cancel-ზე უსაფრთხო ხელწერა: `BlockFile` `Rc<OwnedFd>`-ით აზიარებს descriptor-ს, მომავალში დაბნევის შემთხვევაში in-flight ოპერაციები მაინც ამახსოვრებენ descriptor-ს, ბოლო owner-ი ახორციელებს რეალურ close-ს.
- buffer-ები მიმკვიდრე core-ზე რჩება: დაშლილი buffer-ები [hio_slab](https://docs.rs/hio_slab)-ის guard-ის მიერ completed ან cancel-ისას გადმოიქმნება და ითავისუფლება; დაკარგული payload slot-ის გვერდით აპარკირებულია და ყოველთვის მისი შემომქმედი core-ის destructor-ში განადგურდება.
- გაერთიანებული ფაილის contract: `FsBlockHost` backend-ციკლსა და disk pool-ს აბსტრაქტურობს, `op` მოდული generic-ად ახორციელებს open/read/write/sync/alloc/advise/stat, directory ოპერაციებს, hash read/write, byte-range locks და link ოპერაციებს.
- append-write სემантиკა: append handler-ის hash write `writev`-ით მიდის, `O_APPEND` XNU-ზე `pwritev`-ით დაკარგულს არ ხდის, offset პარამეტრი არ გადაიწერს არსებულ მონაცემებს.
- platform-ობითობა ერთ ადგილში: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` და სხვა Linux-Darwin განსხვავებები `hio_posix`-ის `cfg` ფართებებში ინახება, ეს package მხოლოდ scheduling-ისა და ხელწერის lifecycle-ის პასუხისმგებლობას несს.

## feature-ბორბები

| feature-სახელი | ერთად ჩართული | ახალი features |
| ---------- | -------- | -------------------------------------------------------------- |
| default ცარიელი feature | არა | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

ნონ-Unix target-ებზე არანაირი მოდული არ კომპილირდება, crate მაინც სტანდარტულად მშენებლობაზეა, workspace-ის სრული slice-შემოწმებისთვის.

## ფაილის სტრუქტურა

- `src/lib.rs`: მოდულების ორგანიზაცია და platform-ბორბები.
- `src/pool.rs`: ლაზი disk pool, ორი SPSC ring, submit, cancel, reclaim და worker-ნაკადი.
- `src/file.rs`: cancel-ზე საერთო descriptor-ის `BlockFile` ხელწერა.
- `src/op.rs`: `FsBlockHost`, generic `FsDriver`/`FsExtDriver` ოპერაციების იმპლემენტაცია, და backend-ის forwarding-ისთვის `fs_driver_impl!` / `fs_ext_driver_impl!` macro-ები.

## გამოყენება და interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// მინიმალური wakeup ხელწერა: disk pool-ის ოპერაციის დასრულების შემდეგ ამით იღვიძებს მიმკვიდრე event loop.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // construction-ით worker-ნაკადი სტარტავს; შემდგომი ფაილის ოპერაციები ორ SPSC ring-ზე იგზავნება.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### disk pool

`FsPool::start` ერთადერთი worker-ნაკადს სტარტავს, `start_with_hook` worker-ნაკადის სტარტისას class-ის ან core-ის binding-ს საშუალებას იძლევა; `submit` და `submit_batch` `FsFuture`-ს აბრუნებენ, future-ის დაბნევა cancel-ს წარმოადგენს. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` და `worker_qos` runtime-სტატუსს ავლენენ, `reclaim_idle` idle slot-ებს ამოსწავლის.

### ფაილის ხელწერა

`BlockFile::from_owned_fd` descriptor-ს აფუძნებს, `cloned_fd` in-flight ოპერაციები თითო `Rc<OwnedFd>`-ს ინახავენ, `detach_fd` close-ამდე descriptor-ს აპარკირებს; `belongs_to` განსაზღვრავს ხელწერის მიმკვიდრე driver-ზე მინალობას.

### driver ოპერაციები

`FsBlockHost` backend-ციკლსა და disk pool-ს აბსტრაქტურობს; `hio_fsblock::op`-ის `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` და სხვა generic-ფუნქციები zadgებს pool-ზე გზავნიან და სრულ `FsDriver`/`FsExtDriver` იმპლემენტაციას აბრუნებენ.
