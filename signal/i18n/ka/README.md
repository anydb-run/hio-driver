# hio_signal

hio-ის კროსპლატფორმული პროცესული სიგნალების მონიტორინგის, თბილი დატვირთვისა და ელეგანტური გათიშვის ბიბლიოთეკაა.

ქვედა დონეზე სხვადასხვა ოპერაციული სისტემა `hio_trait::SignalDriver`-ის მეშვეობით გარეთ ერთიან სიგნალურ კონტრაქტს უზრუნველყოფს. ამ საფუძველზე `hio_signal` პლატფორმურ განსხვავებებს ფარავს და გთავაზობთ მდგრად მრავალსიგნალურ ნაკადებს, ერთჯერად ასინქრონულ დალოდვას, მომსახურების ერთიან მართვის ნაკადს `Control`, თრეიდებს შორის უბლოკო დატვირთვისა და გათიშვის ნიშნულებს, აგრეთვე სინქრონულად დამაგრებულ კოლბექ-მონიტორინგს.

გადატვირთვა და გამორთვა კონტრაქტის დონეზე ორი მეტსკვერი სიგნალური სიმრავლეა: Unix იყენებს `SIGHUP`-ს გადატვირთვისთვის, Windows კონსოლის დახურვის მოვლენას გამორთვისთვის. ამიტომ დევეონი არ შეცდომით ითვლის ფანჯრის დახურვას სხარტი გადატვირთვად, და hangup-ს გამორთვად.

`watch_with`, `ShutdownFlag::watch` ან `ReloadFlag::watch`-ის გამოძახება, დაბრუნებამდე, სინქრონულად დაასრულებს ოპერაციული სისტემის სიგნალური პროცესორის რეგისტრაციას. თუ სიგნალი დაბრუნებისთანავე მოვა, ბექენდი მას ხელმისაწვდომობის რიგში ჩააყენებს და ის არ დაიკარგება იმ ფანჯრის დროს, სანამ ასინქრონული დავალება პირველად არ განაწილდება.

## წარმადობის შეფასება

${ ./bench.md }

## ძირითადი მახასიათებლები

- პლატფორმის პირობებზე დამოკიდებული კომპილაციის გარეშე: კოდი ერთიანად იწერება `SignalDriver`-ისა და `SignalSet`-ის მიმართ; მხოლოდ `chan`-ის ფიჩერი (ნაგულისხმევად გამორთული) აკონტროლებს `hio_chan`-ის არხის ბრიჯს.
- მიმდევრობითი დალოდვისას სიგნალები არ კარგავს: `Signal` თავისი ცხოვრების განმავლობაში მუდმივად ინახავს გამოწერილ სიგნალებს; ორ `recv`-ს შორის მოსული მოვლენები შემდეგ დალოდვაზე მაშინვე დაბრუნდება.
- ერთიანი კონტროლის ნაკადი: `Control` ერთი `recv`-ით ერთდროულად იღებს გადატვირთვისა და გამორთვის სიგნალებს, სიგნალის კატეგორიის მიხედვით `ControlEvent`-ად განახევრდება; ერთი და იგივე სიგნალი თუ ორ სიმრავლეშიც მჯდომარეობს, გადატვირთვად ითვლება.
- კროს-თრედული ყოფის-ფრისი პოლინგი: `ShutdownFlag` ერთბაيتიანი ატომური მდგომარობით აღწერს გამორთვას და კონკრეტულ `SignalKind`-ს, `ReloadFlag` კი მონოტონურად მომდევნო ეპოქის მეშვეობით მრავალ თრედს საშუალებას აძლევს ცურის მიხედვით გადატვირთვას დაასკადოს.
- სინქრონული დამაგრება რეისის პირობებისგან: ბექენდის მონიტორინგი ჩაირთვება დავალების შექმნამდე; თუ მიმდინარე თრეიდი `hio_exec`-ის ეგზეკუტორს არ ასრულებს, ხელმისაწვდომობა მაშინვე გათავისუფლდება და დაბრუნდება `SignalError::NoRuntime`.

## ფაილის განლაგება

| ფაილი                | კონტენტი                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | პაკეტის ზედაპირული მიმოხილვა და ხალხური სიმბოლოების ექსპორტი.                                                            |
| `src/error.rs`      | `SignalError`-ის შეცდომის განმარტება და `io::Error`-ის გარდაქმნა.                                         |
| `src/signal.rs`     | მუდმივი სიგნალური ნაკადი `Signal`, ერთჯერადი ასინქრონული დასტუმარი და ერთიანი კონტროლის ნაკადი `Control`.                         |
| `src/flag.rs`       | გამორთვის ნიშანი `ShutdownFlag`, გადატვირთვის ეპოქა `ReloadFlag`, ამოცანის გავალი `SignalWatch` და ქოლბექ მონიტორინგი. |
| `src/chan.rs`       | `chan`-ის ფიჩერის პირობებში არხის ბრიჯი, რომელიც სიგნალებს `hio_chan`-ის ნაკადებად გადასცემს.                              |
| `examples/watch.rs` | სიმულაციის ბეკენდზე ერთიანი კონტროლის ნაკადის, გადატვირთვის ეპოქის პოლინგისა და გამორთვის ნიშნის დემონსტრაცია.                          |

## გამოყენება და ინტერფეისი

```rust
//! დეტერმინირებული სიმულაციის ბეკენდზე ერთიანი სერვისის კონტროლის ნაკადის გაშვება: ერთი [`Control`] handle-ით გადატვირთვისა და გამორთვის მოვლენების განაწილება,
//! [`ReloadFlag`] კროს-თრედულად გადატვირთვის ეპოქის ცვლილების გზიდან გაყვანა, [`ShutdownFlag`] გამორთვის სიგნალის ჩაწერა.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// პოლინგის თრედი გადატვირთვის სიგნალის დასტუმარის მაქსიმალური დრო.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ორივე ნიშანი გაზიარებული ატომური მდგომარობაა, მუშა თრედი ცალკე ცურით გადატვირთვის ეპოქის ცვლილებას ითვლის, ექსპონენტიას კი მოსმენის handle-ი ემატება
  // მოსმენის handle; გაშვების თრედი წარმატებამდე პირველ ეპოქას წაიკითხავს, რათა თრედის გვიან გაშვებისას პირველი გადატვირთვა არ დაკარგოს.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // ერთი კონტროლის handle-ი ორივე კატეგორიის სიგნალებს ერთდროულად მუშაობს: გადატვირთვა მიღებულია — მომუშავე გაგრძელდება, გამორთვა მიღებულია — გასვლა.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // სიგნალების რეგისტრაცია პირველი await-ის წინ სინქრონულად სრულდება; დაბრუნების შემდეგ დაუყოვნებლივ მოსული სიგნალები ბექენდმა რიგში ჩააყენებს და ისინი არ დაიკარგება.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // სიგნალები ერთ-ერთი ინექტივდება, და ორ ინექტივს შორის ექსპონენტიას ჩატარება უზრუნველყოფს, რომ თითოეული მიწოდება ცალკე დააფიქსირდება.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

დემონსტრაცია დეტერმინირებული სიმულაციის ბეკენდზე მუშაობს, გამონაქსვადი ფორმა `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` პოლინგის თრედიმ აღქმული ეპოქაა, მეორე გადატვირთვა უფრო დიდ დროში ჩანს, ამიტომ შეიძლება იყოს `Some(1)` ან `Some(2)`.

## ინტერფეისი

### მუდმივი სიგნალური ნაკადი

`Signal<D>` გთავაზობთ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` და `close`.

- `open` მკაცრად შევამოწმებს სიმრავლის არ-ცარილობას და ყველა სიგნალის მიმდინარე ბეკენდის მიერ მხარდაჭერას, წინააღმდეგ შემთხვევაში შესაბამისად დაბრუნდება `SignalError::EmptySet` ან `SignalError::Unsupported`.
- `open_supported` მოთხოვნილ სიმრავლეს ბეკენდის სიმძლავრესთან გადაკვეთას ახორციელებს, გადაკვეთა ცარილის შემთხვევაში `SignalError::Unsupported` დაბრუნდება; `shutdown` შეესაბამება `SignalSet::TERM`-ს, `shutdown_all` შეესაბამება `SignalSet::SHUTDOWN`-ს, `reload` შეესაბამება `SignalSet::RELOAD`-ს.

### ერთჯერადი ასინქრონული დასტუმარი

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` და `reload` ერთი `await`-ის დროს handle-ს შეიარაღებას ასრულებს და წარბრუნვას ან გაუქმებისას განთავისდება. `wait_any` მკაცრად შევამოწმებს შესვლიან სიმრავლეს, დანარჩენი სასარგებლო ფუნქციები ავტომატურად გამოფილტავს მიმდინარე პლატფორმაზე მიღებული ქვესიმრავლეს.

### ერთიანი სერვისის კონტროლის ნაკადი

`Control<D>` ერთი გადატვირთვის სიმრავლე და ერთი გამორთვის სიმრავლე ერთსა და იმავე მოსმენის handle-ში აერთიანებს.

- `open` ნაგულისხმევ კომბინაციას იყენებს: `SignalSet::SHUTDOWN` გამორთვისთვის, `SignalSet::RELOAD` გადატვირთვისთვის.
- `with_set` მიღებული ორი კონკრეტული სიმრავლე; გაერთიანება ცარილის შემთხვევაში `SignalError::EmptySet` დაბრუნდება, ბეკენდი თუ ერთსაც არ მხარს უჭრის `SignalError::Unsupported` დაბრუნდება.
- `set` ფაქტობრივად შეიარაღებულ სიგნალურ სიმრავლეს დაბრუნება.
- `recv` შემდეგი მოვლენის დასტუმარს, `ControlEvent::Reload` ან `ControlEvent::Shutdown(SignalKind)` დაბრუნება. სიმრავლეები გადაკვეთაში არიან, იგივე სიგნალი `Reload`-ად ითვლება, ამიტომ კონკრეტული სიმრავლეები უნდა იყოს არ-გადაკვეთილი, მათი შემთხვევაში გამორთვის სიგნალი გადატვირთვად გადაქვეითდება.
- `recv` იღებს `&mut self`-ს, ამიტომ ერთი და იმავე ხელმისაწვდომობით ორი await-ის ერთდროულად დაწყება შეუძლებელია; ტიპების სისტემა უზრუნველყოფს, რომ დრაივერი მხოლოდ ერთ გამღვიძებელს რეგისტრირებს.
- `close` მოსმენის handle-ს განთავისდება.

### კროს-თრედული გამორთვა და გადატვირთვის ნიშნები

`ShutdownFlag` გთავაზობთ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`-ს, აგრეთვე მიმდინარე ეგზეკუტორთან დაკავშირებულ `watch`, `watch_shutdown` და `watch_shutdown_all`-ს.

`ReloadFlag` მონოტონური ეპოქის ღელითია, გთავაზობთ `new`, `epoch`, `trigger`, `changed`, `watch` და `watch_set`. `changed(&mut seen)` ეპოქის წინ წასვლისას ცურს განახლებს და `true`-ს დაბრუნება; მრავალი თრედი ცალ-ცალკე ცურით ერთსა და იმავე გადატვირთვას დამოუკიდებლად აღიქვამს, ორ პოლინგს შორის მისული მრავალი გადატვირთვა ერთ აღქმაზე გაერთიანდება, მაგრამ ეპოქის მნიშვნელობა დაკარგვას არ დაუშვებდეს.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` და `watch_control_with` აბრუნებს `SignalWatch`-ს. `watch_control_with` `ControlEvent`-ის მიხედვით კოლბექს ასრულებს და ეკვივალენტურია `Control`-ის სინქრონული გახსნისა და შემდეგ მოვლენების თითო-თითო გადაცემისა. `SignalWatch`-ის დესტრუქციისას ის დავალებას გამოეყოფა და მონიტორინგი ძალაში დარჩება; ასევე შეიძლება გამოიძახოთ `cancel`, `abort` ან `is_finished` მონიტორინგის აქტიურად გასაუქმებლად და მდგომარეობის შესამოწმებლად.

### არხის ბრიჯი

`chan`-ის ფიჩერის ჩართვის შემდეგ სიგნალები შეიძლება გადაიცეს `hio_chan`-ის ასინქრონულ ნაკადებად.

- `watch_to_chan` ახსნის სიგნალების ნაკრებს და თითოეულ `SignalKind`-ს წერს მომხმარებლის მიერ მოწოდებულ `MAsyncTx`-ში.
- `watch_chan` აბრუნებს `SignalKindChan`-ს, ანუ `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` აბრუნებს `ControlChan`-ს, ანუ `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` და `watch_shutdown_all_close` აბრუნებს როგორც მონიტორინგის ხელმისაწვდომობას, ისე არხის დახურვის ხელმისაწვდომობას, რათა გათიშვისას ქვედა დონეზე მყოფ მხარეს შეატყობინოს; პირველი მიწოდება, ბექენდის შეცდომა ან მონიტორინგის გაუქმება/შეწყვეტა დახურვის სიგნალს აგზავნის.

მას შემდეგ, რაც მიმღები მხარე ყველა ხელმისაწვდომობას გაათავისუფლებს ან გამოიძახებს `SignalWatch::cancel`/`abort`, გადაცემის დავალება შემდეგ მიწოდებაზე დასრულდება.

### შეცდომები

`SignalError` ოთხ ტიპის მდგომარეობას განასხვავებს: `Io` ქვედა დონის სისტემურ შეცდომებს გამჭვირვალედ გადასცემს, `EmptySet` ცარიელ სიგნალურ ნაკრებს ნიშნავს, `Unsupported` მიუთითებს, რომ ბექენდი მოთხოვნილ სიგნალს არ უჭერს მხარს, ხოლო `NoRuntime` — რომ მიმდინარე თრეიდი `hio_exec`-ის შესრულების კონტექსტში არ არის; ასევე განხორციელებულია `From<SignalError> for io::Error`.

## წარმადობის შეფასების დეტალები

${ ./bench/detail.md }
