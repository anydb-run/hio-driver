# hio_fsblock

hio-ის ready-type backend-ის საერთო ბლოკირებელი ფაილის ძრავი, Linux-ის `epoll`-ისა და macOS-ის `kqueue`-ის მიერ გაზოგული: ლაზი დასაწყისი ერთი worker-ნაკადის disk pool, thread-შუა cancel-ზე უსაფრთხო ფაილის ხელწერა, და `FsDriver`-ისა და `FsExtDriver`-ის გენერალური იმპლემენტაცია.

ready-ციკლი პირდაპირ ვერ აქრობს ჩვეულებრივ ფაილებს, ამიტომ ყველა პოტენციურად ბლოკირებელი გამოძახება disk pool-ის worker-ნაკადს მიეცევა. ძრავის ერთ ადგილას შეკრების შემდეგ, ორივე backend მხოლოდ event loop-სა და ready-ტაბულას ინახავს და აღარ ინახავს ფაილთა სისტემის კოდის ცალ-ცალკე ასლს.

## ბირთვის მახასიათებლები

- დისკის პულის დაყოვნებული გაშვება: `FsPool` მხოლოდ პირველი ფაილური ოპერაციისას ქმნის ერთადერთ სამუშაო ნაკადს; სუფთა ქსელური ციკლი დისკის ნაკადებსა და წრიულ მეხსიერებას არ იკავებს.
- დაწოხვის ჰუკი: `FsPool` ახორციელებს `hio_trait::AuxDrain`-ს (რომელიც ხელახლა ექსპორტდება `hio_posix::aux`-დან), მომზადების ციკლი ძილში შესვლამდე ამოწოფავს დასრულებულ ელემენტებს.
- ერთი cache-line ring slot: ბირთვი და worker-ნაკადი ორი 128 B-ში ამოწონილი single-producer/single-consumer ring-ით აკვიაფებენ zadgებს, `FsOp`, `SubJob` და `DoneJob` ყველა ერთ cache-line-შია შეზღუდული.
- cancel-ზე უსაფრთხო ხელწერა: `BlockFile` `Rc<OwnedFd>`-ით აზიარებს descriptor-ს, მომავალში დაბნევის შემთხვევაში in-flight ოპერაციები მაინც ამახსოვრებენ descriptor-ს, ბოლო owner-ი ახორციელებს რეალურ close-ს.
- buffer-ები მიმკვიდრე core-ზე რჩება: დაშლილი buffer-ები [hio_slab](https://docs.rs/hio_slab)-ის guard-ის მიერ completed ან cancel-ისას გადმოიქმნება და ითავისუფლება; დაკარგული payload slot-ის გვერდით აპარკირებულია და ყოველთვის მისი შემომქმედი core-ის destructor-ში განადგურდება.
- გაერთიანებული ფაილის contract: `FsBlockHost` backend-ციკლსა და disk pool-ს აბსტრაქტურობს, `op` მოდული generic-ად ახორციელებს open/read/write/sync/alloc/advise/stat, directory ოპერაციებს, hash read/write, byte-range locks და link ოპერაციებს.
- append-write სემантиკა: append handler-ის hash write `writev`-ით მიდის, `O_APPEND` XNU-ზე `pwritev`-ით დაკარგულს არ ხდის, offset პარამეტრი არ გადაიწერს არსებულ მონაცემებს.
- platform-ობითობა ერთ ადგილში: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` და სხვა Linux-Darwin განსხვავებები `hio_posix`-ის `cfg` ფართებებში ინახება, ეს package მხოლოდ scheduling-ისა და ხელწერის lifecycle-ის პასუხისმგებლობას несს.

## feature-ბორბები

| feature-სახელი | ერთად ჩართული | ახალი features |
| ---------- | -------- | -------------------------------------------------------------- |
| ნაგულისხმევ ცარიელი ფიჩერა | არა       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

ნონ-Unix target-ებზე არანაირი მოდული არ კომპილირდება, crate მაინც სტანდარტულად მშენებლობაზეა, workspace-ის სრული slice-შემოწმებისთვის.

## ფაილის სტრუქტურა

- `src/lib.rs`: მოდულების ორგანიზაცია და platform-ბორბები.
- `src/pool.rs`: ლაზი disk pool, ორი SPSC ring, submit, cancel, reclaim და worker-ნაკადი.
- `src/file.rs`: cancel-ზე საერთო descriptor-ის `BlockFile` ხელწერა.
- `src/op/`: `FsBlockHost`, ჟენერული `FsDriver`/`FsExtDriver` ოპერაციები `file.rs` / `dir.rs`-ში, ასევე `macros.rs`-ში `impl_fsblock_file!`, `fs_driver_impl!` და `fs_ext_driver_impl!`.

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

`FsPool::start` აშვებს ერთადერთ სამუშაო ნაკადს; `submit` და `submit_batch` ბრუნვენ `FsFuture`-ს, future-ის გამოყენების შეწყვეტა კი გაუქმებას ნიშნავს. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` და `worker_qos` ავლენს საშვებო მდგომარეობას, ხოლო `reclaim_idle` თავისუფალ სლოტებს იბრუნებს.

### ფაილის ხელწერა

`BlockFile::from_owned_fd` descriptor-ს აფუძნებს, `cloned_fd` in-flight ოპერაციები თითო `Rc<OwnedFd>`-ს ინახავენ, `detach_fd` close-ამდე descriptor-ს აპარკირებს; `belongs_to` განსაზღვრავს ხელწერის მიმკვიდრე driver-ზე მინალობას.

### driver ოპერაციები

`FsBlockHost` აბსტრაქტირებს უკანა წრეს და დისკის პულს; `hio_fsblock::op`-ის ჟენერული ფუნქციები `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` და სხვები მოთხოვნებს აგზავნიან პულში და დაბრუნებენ სრულ `FsDriver`/`FsExtDriver` ახორციელებას. `run_fd_blocking` იძლევა საშუალებას, რომ კლოზურა `Rc<OwnedFd>`-ის შენარჩუნებით შეუდგეს მუშა სოკს, `file_target` ჯერ ავადებს ხელკოლის მფლობელობას, შემდეგ იღებს დესკრიპტორს.

`()` ან `bool` მბრუნავი ოპერაციები `run_blocking_unit_with` / `run_blocking_bool_with`-ს გადიან (`run_fd_blocking_unit` / `run_fd_blocking_bool` მათი ფაილური დესკრიპტორის ვერსიებია): შედეგი დასრულებულ ელემენტთან ერთად ბრუნდება და ცალკე შედეგის სლოტი აღარ იყოფა.

ჰეშირებული წაკითხვა-წერა ბუფერს პირდაპირ პულშირებულ სეგმენტების ცხრილში ყოფს; სეგმენტების ცხრილის განლაგება ბირთვის `iovec`-ის შესაბამისია, ხოლო ხაზის შინაარსზე მეტი მოცულობის ვექტორებისთვის შუალედური წაიქცვების ცხრილი აღარ მშენდება.
