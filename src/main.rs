//! The Null0z desktop app (the coin's design/usability.md, "What the desktop app is"; the screens of the
//! `null0z-design` repository). A wallet first: the first run makes or restores one and seals its 24 words under a
//! passphrase; each run after opens with the passphrase onto Home. It drives the coin's `wallet` program, shipped
//! beside it, on the same folder `start` uses: once open, as `wallet serve`, which holds the wallet so this process
//! keeps no key, and asks the passphrase again for each payment.

// On Windows no console window opens beside the app's own.
#![windows_subsystem = "windows"]

mod icon;
mod node;
mod router;
mod style;
mod wallet;
mod words;

use iced::widget::{
    Column, Row, button, checkbox, column, container, qr_code, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length, Task, clipboard, padding};
use icon::icon;
use std::path::PathBuf;
use std::sync::Arc;
use wallet::{Chain, Refusal, Secret, Service};
use words::{said, word};

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(|_: &App| word("app.title").to_owned())
        .theme(|_: &App| style::theme())
        .default_font(style::SANS)
        .window_size((1040.0, 720.0))
        .run()
}

/// The words typed back to show they were written down, counted from one.
const CHECKED: [usize; 3] = [4, 11, 19];
/// The fewest characters a passphrase has, as in `start`. Provisional.
const LEAST: usize = 8;

/// What is on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Screen {
    /// First run: make a new wallet or restore one.
    Setup,
    /// First run: the new wallet's 24 words, to write down.
    Words,
    /// First run: three of them typed back.
    Check,
    /// First run: a wallet's 24 words typed in.
    Restore,
    /// First run: the passphrase that seals the words.
    Passphrase,
    /// The wallet is locked: the passphrase opens it.
    Locked,
    /// The two balances.
    Home,
    /// This wallet's addresses.
    Receive,
    /// A payment to fill in.
    Send,
    /// A payment being proven and sent.
    Sending,
    /// A payment the node took.
    Sent,
    /// A payment refused.
    Failed,
    /// A move between the balances.
    Move,
    /// What was sent and received.
    Activity,
    /// Run a node: what it is and the choice to start one, or the node running.
    Node,
    /// The private network, and a browser opened through it.
    Network,
}

/// Whether amounts show, or dots in their place for someone looking over a shoulder.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Amounts {
    Shown,
    Hidden,
}

impl Amounts {
    /// Hidden if shown, shown if hidden.
    fn other(self) -> Self {
        if self == Self::Shown { Self::Hidden } else { Self::Shown }
    }
}

/// Which of Activity's lines show.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    All,
    In,
    Out,
    Waiting,
}

/// A payment as reviewed: to whom, how much in units, and its memo.
#[derive(Clone, Debug, Default, PartialEq)]
struct Payment {
    to: String,
    amount: u64,
    memo: String,
    /// A move from the public balance into the private one, which has no address.
    shield: bool,
}

impl Payment {
    /// The most fee it can pay.
    fn most(&self) -> u64 {
        if self.shield { wallet::SHIELD_MOST } else { wallet::MOST }
    }

    /// The balance it lands in.
    fn into(&self) -> &'static str {
        if self.shield || !wallet::public(&self.to) { "balance.private" } else { "balance.public" }
    }
}

/// What the person did, or what a program answered.
#[derive(Clone, Debug)]
enum Message {
    /// Make a new wallet (`true`) or restore one, on the first screen.
    Chosen(bool),
    /// Go on from a first-run screen.
    Next,
    /// Back to the first-run screen before.
    Back,
    /// The new wallet's words, from `wallet new`.
    Made(Result<Secret, String>),
    /// The box "I have written them down" ticked or not.
    Written(bool),
    /// A field's text: its place on the screen and what is in it now.
    Typed(usize, Secret),
    /// The wallet program has checked the restored words.
    Done(Result<(), String>),
    /// The wallet's service, open: the words sealed on the first run, or the passphrase taken.
    Opened(Result<Arc<Service>, String>),
    /// Another screen, from the side list.
    Go(Screen),
    /// The balances in NLZ, private and public, and the older notes that move at the next payment.
    Balance(wallet::Balances),
    /// The private address and the public one.
    Addresses((String, String)),
    /// The service refused a read.
    Refused(Refusal),
    /// What the service told unasked, and which service told it.
    Event(u64, wallet::Event),
    /// Text for the clipboard.
    Copy(String),
    /// Forget the passphrase and lock the wallet.
    Lock,
    /// Hide the amounts, or show them again.
    Hide,
    /// The clipboard's text, for the field To.
    Paste,
    /// The whole private balance, less the fee, for the field Amount.
    All,
    /// A second of proving gone.
    Tick,
    /// The service's answer to a payment.
    Paid(Result<(), Refusal>),
    /// Back to the payment, to change it or send another.
    Change,
    /// A move from the public balance into the private one (`true`), or back.
    Direction(bool),
    Ask(Asked),
    /// Activity's lines, read.
    Listed(Vec<wallet::Entry>),
    /// Which of Activity's lines to show.
    Show(Shown),
    /// An Activity line opened beside the list.
    Pick(usize),
    /// Run a node as a node that mines (`true`) or not.
    Mine(bool),
    /// Start the node.
    Start,
    /// The node is ready to start: its mining address written where it mines.
    Ready(Result<(), String>),
    /// Stop the node.
    Stop,
    /// Read the node's log again.
    Watch,
    /// Send the refused payment to the node directly.
    Direct,
    /// See whether the wallet has sat idle long enough to lock.
    Idle,
    /// Start the private network and open a browser through it.
    Private,
    /// What NLZ Router said, and which start of it said it.
    Heard(u64, router::Said),
    /// The fields have stayed this payment a moment: ask the wallet its fee.
    Price(Payment),
    /// The wallet's fee for a payment, or its refusal.
    Priced(Payment, Result<u64, String>),
}

/// The private network as the app last heard it.
#[derive(Default)]
struct Private {
    /// NLZ Router while the app runs it, and what it says.
    child: Option<(std::process::Child, router::Heard)>,
    /// Which start of it this is.
    run: u64,
    /// Where its proxy listens, once connected.
    proxy: Option<String>,
    /// Its exit relay's name.
    exit: Option<String>,
    /// Whether it stopped.
    stuck: bool,
    /// Why it opened no browser.
    no_browser: Option<String>,
}

/// How long the wallet stays open with nothing done in it. Provisional, as the review's.
const IDLE: std::time::Duration = std::time::Duration::from_mins(10);

/// The app's state.
struct App {
    /// The folder everything is kept in.
    folder: PathBuf,
    /// What is on screen.
    screen: Screen,
    /// A new wallet (`true`) or a restore, as chosen on the first screen.
    new: bool,
    /// The new wallet's words, or the restored ones once counted.
    words: Secret,
    /// Whether "I have written them down" is ticked.
    written: bool,
    /// The fields on the screen, in order; a payment's passphrase the fourth.
    fields: Vec<Secret>,
    /// The wallet's service, while the app has one.
    service: Option<Arc<Service>>,
    /// What went wrong last, said under the screen.
    error: Option<String>,
    /// Why the payment on screen was refused.
    failure: Option<Refusal>,
    /// The balances, private and public, once read.
    balances: Option<(String, String)>,
    /// The older notes that move before the next payment (protocol 15).
    moves: u64,
    /// The mining rewards not yet spendable, in NLZ, and the first block one of them can be spent at.
    mining: Option<(String, u64)>,
    /// The coins too old to spend until the wallet moves them, in NLZ.
    older: Option<String>,
    /// The private address and the public one, once read, and the public one as a QR code.
    addresses: Option<(String, String, Option<qr_code::Data>)>,
    /// The address Receive shows.
    asked: Asked,
    /// The payment last reviewed, and the seconds it has been proving.
    payment: (Payment, u64),
    /// The fee the payment last sent paid, as the wallet said.
    paid: Option<u64>,
    /// Whether a move is from the public balance into the private one.
    shielding: bool,
    /// Whether amounts show.
    amounts: Amounts,
    /// When the person last did something.
    touched: std::time::Instant,
    /// The node this app started, whether Run a node mines, and what its log says.
    node: (Option<std::process::Child>, bool, node::Seen),
    /// Activity's lines once read, which of them show, and the one opened.
    activity: (Vec<wallet::Entry>, Shown, Option<usize>),
    /// The screen the payment on screen was made on: Send or Move.
    from: Screen,
    /// The payment the wallet was last asked the fee of, and its answer once given.
    priced: Option<(Payment, Option<Result<u64, String>>)>,
    /// The fee All left room for, while the amount is still all of the balance.
    all: Option<u64>,
    /// The private network.
    private: Private,
    /// How the wallet stands with the chain.
    chain: Chain,
    /// The first-run screen, or Locked, whose wallet program is at work: its button waits for it.
    busy: Option<Screen>,
}

impl App {
    /// The app at its start: the first run if the folder has no words, else locked.
    fn new() -> Self {
        Self::at(wallet::folder())
    }

    /// The app on `folder`.
    fn at(folder: PathBuf) -> Self {
        let first = std::fs::metadata(folder.join("words")).map_or(true, |file| file.len() == 0);
        Self {
            folder,
            screen: if first { Screen::Setup } else { Screen::Locked },
            new: true,
            words: Secret::default(),
            written: false,
            fields: vec![Secret::default(); 4],
            service: None,
            error: None,
            failure: None,
            balances: None,
            moves: 0,
            mining: None,
            older: None,
            addresses: None,
            payment: (Payment::default(), 0),
            paid: None,
            priced: None,
            all: None,
            asked: Asked::Private { full: false },
            shielding: true,
            amounts: Amounts::Shown,
            from: Screen::Send,
            activity: (Vec::new(), Shown::All, None),
            node: (None, true, node::Seen::default()),
            touched: std::time::Instant::now(),
            private: Private::default(),
            chain: Chain::Reading(None),
            busy: None,
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // What a person does, not what a program answers, keeps the wallet open.
        let answer = matches!(
            message,
            Message::Tick
                | Message::Watch
                | Message::Idle
                | Message::Price(_)
                | Message::Priced(..)
                | Message::Balance(_)
                | Message::Addresses(_)
                | Message::Listed(_)
                | Message::Refused(_)
                | Message::Event(..)
                | Message::Heard(..)
                | Message::Ready(_)
                | Message::Made(_)
                | Message::Done(_)
                | Message::Opened(_)
                | Message::Paid(_)
        );
        if !answer {
            self.touched = std::time::Instant::now();
        }
        let task = self.step(message);
        // A payment whose fields changed is priced once they rest half a second, so typing does not run the wallet
        // at each key.
        let payment = self.payment().filter(|_| self.forming());
        match payment {
            Some(payment) if self.priced.as_ref().is_none_or(|(priced, _)| *priced != payment) => {
                self.priced = Some((payment.clone(), None));
                let rest =
                    Task::perform(off(move || std::thread::sleep(std::time::Duration::from_millis(500))), |()| ());
                Task::batch([task, rest.map(move |()| Message::Price(payment.clone()))])
            }
            _ => task,
        }
    }

    /// What a message does.
    fn step(&mut self, message: Message) -> Task<Message> {
        self.error = None;
        if matches!(message, Message::Made(_) | Message::Done(_) | Message::Opened(_)) {
            self.busy = None;
        }
        match message {
            Message::Chosen(new) => self.new = new,
            Message::Next if self.busy.is_some() => {}
            Message::Next => return self.next(),
            Message::Back => {
                // Never back past words already shown: a new wallet's words are made once.
                self.screen = match self.screen {
                    Screen::Check => Screen::Words,
                    Screen::Passphrase if self.new => Screen::Words,
                    Screen::Passphrase => Screen::Restore,
                    _ => Screen::Setup,
                };
                self.clear();
            }
            Message::Made(Ok(words)) => {
                self.words = words;
                self.written = false;
                self.screen = Screen::Words;
            }
            Message::Written(written) => self.written = written,
            Message::Typed(at, typed) => return self.typed(at, typed),
            Message::Done(Ok(())) => {
                self.clear();
                self.screen = Screen::Passphrase;
            }
            Message::Opened(Ok(service)) => return self.opened_with(service),
            Message::Go(screen) => return self.go(screen),
            Message::Balance(wallet::Balances { private, public, moves, mining, older }) => {
                (self.balances, self.moves, self.mining, self.older) = (Some((private, public)), moves, mining, older);
            }
            Message::Addresses((private, public)) => {
                let code = qr_code::Data::new(&public).ok();
                self.addresses = Some((private, public, code));
            }
            Message::Copy(copied) => return clipboard::write(copied),
            Message::Paste => return clipboard::read().map(|read| Message::Typed(0, Secret(read.unwrap_or_default()))),
            Message::All => self.all(wallet::MOST, true),
            Message::Tick if self.screen == Screen::Sending => {
                self.payment.1 += 1;
                return second();
            }
            Message::Price(payment) => return self.price(payment),
            Message::Priced(payment, fee) => {
                if let Some((priced, answer)) = &mut self.priced
                    && *priced == payment
                {
                    *answer = Some(fee.clone());
                    self.fit(fee.ok());
                }
            }
            Message::Paid(said) => self.paid(said),
            Message::Change => self.change(),
            Message::Direction(shielding) => self.shielding = shielding,
            Message::Ask(asked) => self.asked = asked,
            Message::Listed(entries) => self.activity = (entries, self.activity.1, None),
            Message::Show(shown) => self.activity = (std::mem::take(&mut self.activity.0), shown, None),
            Message::Pick(at) => self.activity.2 = Some(at),
            Message::Direct if self.screen == Screen::Failed => return self.pay(true),
            Message::Mine(mine) => self.node.1 = mine,
            Message::Start => return self.ready(),
            Message::Ready(Ok(())) if self.node.0.is_none() => return self.begin(),
            Message::Stop => {
                if let Some(mut child) = self.node.0.take() {
                    self.error = node::stop(&self.folder, &mut child).err();
                }
            }
            Message::Watch if self.screen == Screen::Node && self.node.0.is_some() => {
                self.node.2 = node::seen(&node::tail(&self.folder));
                return watch();
            }
            // A payment on its way is not interrupted; the wallet locks once it is done and idle again.
            Message::Idle if self.screen == Screen::Sending => return idle(),
            Message::Idle if self.opened_now() && self.touched.elapsed() >= IDLE => return self.step(Message::Lock),
            Message::Idle if self.opened_now() => return idle(),
            Message::Event(run, event) if self.service.as_ref().is_some_and(|service| service.run == run) => {
                return self.told(event);
            }
            Message::Private => return self.private(),
            Message::Heard(run, said) if run == self.private.run => return self.heard(said),
            Message::Tick
            | Message::Watch
            | Message::Idle
            | Message::Direct
            | Message::Ready(Ok(()))
            | Message::Event(..)
            | Message::Heard(..) => {}
            Message::Lock => return self.lock(),
            Message::Hide => self.amounts = self.amounts.other(),
            // The chain is not read yet: the service tells when it is, and the screen reads again.
            Message::Refused(refusal) if refusal.code == "node" && refusal.message.contains("not read yet") => {}
            Message::Refused(refusal) if refusal.code == "locked" => return self.step(Message::Lock),
            Message::Refused(refusal) => self.error = Some(refusal.message),
            Message::Made(Err(error))
            | Message::Done(Err(error))
            | Message::Opened(Err(error))
            | Message::Ready(Err(error)) => self.failed(error),
        }
        Task::none()
    }

    /// What went wrong, said on the screen. A passphrase that did not open the wallet is not left in its field.
    fn failed(&mut self, error: String) {
        if self.screen == Screen::Locked {
            self.clear();
        }
        self.error = Some(error);
    }

    /// The node started, once the folder is ready for it, and watched.
    fn begin(&mut self) -> Task<Message> {
        match node::start(&self.folder, self.node.1) {
            Ok(child) => {
                self.node.0 = Some(child);
                watch()
            }
            Err(error) => {
                self.error = Some(error);
                Task::none()
            }
        }
    }

    /// Locked: the balances and every field wiped here, and the service told to wipe what it keeps.
    fn lock(&mut self) -> Task<Message> {
        (self.balances, self.failure, self.mining, self.chain) = (None, None, None, Chain::Reading(None));
        self.screen = Screen::Locked;
        self.clear();
        let Some(service) = self.service.clone() else { return Task::none() };
        Task::perform(off(move || service.ask("lock", &[])), |_| ()).discard()
    }

    /// A field's new text. Words pasted in were on the clipboard, where any program reads them: it is emptied at
    /// once.
    fn typed(&mut self, at: usize, typed: Secret) -> Task<Message> {
        // An amount typed by hand is no longer all of the balance.
        self.all = self.all.filter(|_| at != 1);
        let before = self.fields.get(at).map_or(0, |field| field.0.chars().count());
        let pasted = self.screen == Screen::Restore && typed.0.chars().count() > before + 1;
        if let Some(field) = self.fields.get_mut(at) {
            *field = typed;
        }
        // A passphrase typed again is no longer the wrong one.
        if at == 3 && self.forming() {
            self.failure = None;
        }
        if pasted { clipboard::write(String::new()) } else { Task::none() }
    }

    /// Asks the wallet the fee of `payment`, if the form still makes it.
    fn price(&self, payment: Payment) -> Task<Message> {
        if let Some(service) = self.service.clone()
            && self.forming()
            && self.priced.as_ref().is_some_and(|(priced, _)| *priced == payment)
        {
            return Task::perform(
                off(move || {
                    let fee = wallet::fee(&service, &payment.to, payment.amount, payment.shield);
                    // The form lets through only what the balance covers: too little then means its notes are
                    // spent by a payment still waiting for a block.
                    let waiting = |refusal: Refusal| match refusal.message.as_str() {
                        "too little" => word("send.error.waiting").to_owned(),
                        _ => refusal.message,
                    };
                    (payment, fee.map_err(waiting))
                }),
                |(payment, fee)| Message::Priced(payment, fee),
            );
        }
        Task::none()
    }

    /// Goes on from the screen shown, if what is typed there allows it.
    fn next(&mut self) -> Task<Message> {
        // Copies of what was typed, the words or the passphrase among them: wiped when they go.
        let typed: Vec<Secret> = self.fields.iter().map(|field| Secret(field.0.trim().to_lowercase())).collect();
        match self.screen {
            Screen::Setup if self.new => {
                self.busy = Some(self.screen);
                return Task::perform(off(move || wallet::run(&["new"], None)), |made| {
                    // Kept as the program wrote them, so no unwiped copy is left behind.
                    Message::Made(made.map(Secret))
                });
            }
            Screen::Setup => self.screen = Screen::Restore,
            Screen::Words if self.written => self.screen = Screen::Check,
            Screen::Check => {
                let words: Vec<&str> = self.words.0.split_whitespace().collect();
                let wrong = CHECKED.iter().zip(&typed).find(|(n, typed)| words.get(**n - 1) != Some(&typed.0.as_str()));
                match wrong {
                    Some((n, _)) => self.error = Some(said("first.check.wrong", &[("n", &n.to_string())])),
                    None => self.screen = Screen::Passphrase,
                }
            }
            Screen::Restore => {
                let words = Secret(typed[0].0.split_whitespace().collect::<Vec<_>>().join(" "));
                let count = words.0.split_whitespace().count();
                if count != 24 {
                    self.error = Some(said("first.restore.count", &[("n", &count.to_string())]));
                    return Task::none();
                }
                self.words = words.clone();
                self.busy = Some(self.screen);
                return Task::perform(off(move || wallet::run(&["address", "0"], Some(&words)).map(drop)), |checked| {
                    Message::Done(checked.map_err(|_| word("first.restore.no_wallet").to_owned()))
                });
            }
            Screen::Passphrase => {
                if self.fields[0].0.chars().count() < LEAST {
                    self.error = Some(said("first.pass.short", &[("least", &LEAST.to_string())]));
                } else if self.fields[0] != self.fields[1] {
                    self.error = Some(word("first.pass.differ").to_owned());
                } else {
                    // The service seals the words, new or restored, under the passphrase, and opens the wallet.
                    self.busy = Some(self.screen);
                    let (folder, words, passphrase) = (self.folder.clone(), self.words.clone(), self.fields[0].clone());
                    return Task::perform(
                        off(move || {
                            wallet::settle(&folder)?;
                            let service = Service::start(&folder)?;
                            let fields = [("words", wallet::Value::Text(&words.0)), pass(&passphrase)];
                            service.ask("restore", &fields).map_err(|refusal| refusal.message)?;
                            Ok(Arc::new(service))
                        }),
                        Message::Opened,
                    );
                }
            }
            Screen::Send | Screen::Move | Screen::Failed => return self.pay(false),
            Screen::Locked => {
                self.busy = Some(self.screen);
                // The service is kept while its node answers; else a new one follows the next node that does.
                let (folder, kept, passphrase) = (self.folder.clone(), self.service.clone(), self.fields[0].clone());
                return Task::perform(
                    off(move || {
                        let service = match kept.filter(|kept| wallet::node_at(&folder).as_ref() == Some(&kept.node)) {
                            Some(kept) => kept,
                            None => Arc::new(Service::start(&folder)?),
                        };
                        service.ask("unlock", &[pass(&passphrase)]).map_err(|refusal| match refusal.code.as_str() {
                            "passphrase" => word("locked.wrong").to_owned(),
                            _ => refusal.message,
                        })?;
                        Ok(service)
                    }),
                    Message::Opened,
                );
            }
            _ => {}
        }
        if self.error.is_none() {
            self.clear();
        }
        Task::none()
    }

    /// The wallet open in `service`: Home, and the service's events listened to if it is a new one.
    fn opened_with(&mut self, service: Arc<Service>) -> Task<Message> {
        self.clear();
        self.words = Secret::default();
        let new = self.service.as_ref().is_none_or(|kept| kept.run != service.run);
        let listened = if new { listen(&service) } else { Task::none() };
        self.service = Some(service);
        // A node that was running when the app last closed runs again.
        let run = std::fs::read_to_string(self.folder.join("run")).unwrap_or_default();
        self.node.1 = run.trim() != "node";
        let resumed = if matches!(run.trim(), "node" | "miner") { self.ready() } else { Task::none() };
        Task::batch([self.go(Screen::Home), resumed, idle(), listened])
    }

    /// What an event of the service does: the screen read again once the chain is, Locked once the service locked
    /// or ended.
    fn told(&mut self, event: wallet::Event) -> Task<Message> {
        let service = self.service.clone();
        let again = || service.as_deref().map_or_else(Task::none, listen);
        match event {
            wallet::Event::Node(chain) => {
                self.chain = chain;
                // What the wallet refused before this block it may allow now: the payment is priced again.
                self.priced = None;
                let read = matches!(chain, Chain::Read(_)) && self.opened_now();
                Task::batch([if read { self.reads(self.screen) } else { Task::none() }, again()])
            }
            wallet::Event::Locked if self.opened_now() => Task::batch([self.step(Message::Lock), again()]),
            wallet::Event::Locked => again(),
            wallet::Event::Ended => {
                self.service = None;
                let task = if self.opened_now() { self.step(Message::Lock) } else { Task::none() };
                self.error = Some(word("error.ended").to_owned());
                task
            }
        }
    }

    /// Starts NLZ Router, which opens a browser through it once connected.
    fn private(&mut self) -> Task<Message> {
        if self.private.child.is_some() {
            return Task::none();
        }
        match router::start() {
            Ok(started) => {
                self.private = Private { child: Some(started), run: self.private.run + 1, ..Private::default() };
                self.hear()
            }
            Err(error) => {
                self.private.stuck = true;
                self.error = Some(error);
                Task::none()
            }
        }
    }

    /// A message with what NLZ Router says next.
    fn hear(&self) -> Task<Message> {
        let Some((_, heard)) = &self.private.child else { return Task::none() };
        let (run, heard) = (self.private.run, Arc::clone(heard));
        Task::perform(off(move || router::next(&heard)), move |said| Message::Heard(run, said))
    }

    /// What NLZ Router said: connected, its exit, the browser it opened or why none; or that it stopped.
    fn heard(&mut self, said: router::Said) -> Task<Message> {
        let private = &mut self.private;
        match said {
            router::Said::Proxy(proxy) => private.proxy = Some(proxy),
            router::Said::Exit(exit) => private.exit = Some(exit),
            router::Said::Browser(Ok(_)) => {}
            router::Said::Browser(Err(why)) => private.no_browser = Some(why),
            router::Said::Ended => {
                if let Some((mut child, _)) = private.child.take() {
                    let _ = child.kill().and_then(|()| child.wait());
                }
                (private.proxy, private.stuck) = (None, true);
                return Task::none();
            }
        }
        self.hear()
    }

    /// Makes the node ready to start: where it mines to, the wallet's first address, written if it is not there.
    fn ready(&self) -> Task<Message> {
        let (service, folder, mine) = (self.service.clone(), self.folder.clone(), self.node.1);
        Task::perform(
            off(move || {
                if mine && !folder.join("address").exists() && !folder.join("rewards").exists() {
                    let service = service.ok_or_else(|| word("error.ended").to_owned())?;
                    let (address, _) = wallet::addresses(&service).map_err(|refusal| refusal.message)?;
                    std::fs::write(folder.join("address"), address).map_err(|e| e.to_string())?;
                }
                Ok(())
            }),
            Message::Ready,
        )
    }

    /// Shows `screen`, reading what it needs from the wallet.
    fn go(&mut self, screen: Screen) -> Task<Message> {
        (self.screen, self.failure) = (screen, None);
        if matches!(screen, Screen::Send | Screen::Move) {
            self.clear();
        }
        if screen == Screen::Node {
            self.node.2 = node::seen(&node::tail(&self.folder));
            return watch();
        }
        self.reads(screen)
    }

    /// What `screen` reads from the service: the balances, the addresses or Activity.
    fn reads(&self, screen: Screen) -> Task<Message> {
        let Some(service) = self.service.clone() else { return Task::none() };
        let read = |task: fn(&Service) -> Result<Message, Refusal>| {
            let service = Arc::clone(&service);
            Task::perform(off(move || task(&service)), |read| read.unwrap_or_else(Message::Refused))
        };
        let balance = || read(|service| wallet::balances(service).map(Message::Balance));
        let addresses = || read(|service| wallet::addresses(service).map(Message::Addresses));
        let activity = || {
            read(|service| {
                let (_, home) = wallet::addresses(service)?;
                wallet::activity(service, &home).map(Message::Listed)
            })
        };
        match screen {
            Screen::Activity => activity(),
            Screen::Home => Task::batch([balance(), activity()]),
            Screen::Send => balance(),
            Screen::Receive => addresses(),
            Screen::Move => Task::batch([balance(), addresses()]),
            _ => Task::none(),
        }
    }

    /// Whether a payment's form is on screen: Send or Move.
    fn forming(&self) -> bool {
        matches!(self.screen, Screen::Send | Screen::Move)
    }

    /// The payment the form makes, if it can be sent: an address, an amount above nothing, and with the least fee
    /// no more than the balance it comes from. A move to the public balance pays the wallet's own public address.
    fn payment(&self) -> Option<Payment> {
        let amount = wallet::units(&self.fields[1].0).filter(|amount| *amount > 0)?;
        let shield = self.screen == Screen::Move && self.shielding;
        let (to, memo) = match self.screen {
            Screen::Move if shield => (String::new(), String::new()),
            Screen::Move => (self.addresses.as_ref()?.1.clone(), String::new()),
            _ => (self.fields[0].0.trim().to_owned(), self.fields[2].0.clone()),
        };
        let fits = self.available().is_none_or(|have| amount.checked_add(wallet::FEE).is_some_and(|due| due <= have));
        ((shield || !to.is_empty()) && fits).then_some(Payment { to, amount, memo, shield })
    }

    /// The fee the wallet said `payment` would pay, once it has.
    fn fee(&self, payment: &Payment) -> Option<u64> {
        match &self.priced {
            Some((priced, Some(Ok(fee)))) if priced == payment => Some(*fee),
            _ => None,
        }
    }

    /// The wallet's refusal of the payment in the fields, such as too little to pay it and its fee.
    fn refused(&self) -> Option<&str> {
        match (&self.priced, self.payment()) {
            (Some((priced, Some(Err(refused)))), Some(payment)) if *priced == payment => Some(refused),
            _ => None,
        }
    }

    /// The balance a payment comes from, in units, once read: the public one for a move into the private one, else
    /// the private one.
    /// All of the balance but `fee` as the amount; `again` says the wallet's own fee may still change it.
    fn all(&mut self, fee: u64, again: bool) {
        let all = self.available().map(|have| wallet::coins(have.saturating_sub(fee)));
        self.fields[1] = Secret(all.unwrap_or_default());
        self.all = again.then_some(fee);
    }

    /// All was worked out before the wallet named its fee. A lower fee raises the amount once; if that amount
    /// costs more, or is refused, the room for the highest fee comes back.
    fn fit(&mut self, fee: Option<u64>) {
        match (self.all, fee) {
            (Some(left), Some(fee)) if fee < left => self.all(fee, left == wallet::MOST),
            (Some(left), fee) if fee != Some(left) => self.all(wallet::MOST, false),
            _ => self.all = None,
        }
    }

    fn available(&self) -> Option<u64> {
        let (private, public) = self.balances.as_ref()?;
        wallet::units(if self.screen == Screen::Move && self.shielding { public } else { private })
    }

    /// Whether the wallet is open: a screen past the first run and Locked.
    fn opened_now(&self) -> bool {
        !matches!(
            self.screen,
            Screen::Setup | Screen::Words | Screen::Check | Screen::Restore | Screen::Passphrase | Screen::Locked
        )
    }

    /// Whether a payment is on screen past its form.
    fn paying(&self) -> bool {
        matches!(self.screen, Screen::Sending | Screen::Sent | Screen::Failed)
    }

    /// The service's answer to a payment: sent, or refused, with why. A wrong passphrase is said on the review,
    /// the payment as it was.
    fn paid(&mut self, said: Result<(), Refusal>) {
        match said {
            Ok(()) => self.screen = Screen::Sent,
            Err(refusal) if refusal.code == "passphrase" => {
                self.change();
                self.failure = Some(refusal);
            }
            Err(refusal) => (self.screen, self.failure) = (Screen::Failed, Some(refusal)),
        }
    }

    /// Back to the payment's form, filled as it was, to change it or send it again.
    fn change(&mut self) {
        let (payment, _) = &self.payment;
        let amount = if payment.amount > 0 { wallet::coins(payment.amount) } else { String::new() };
        let to = if self.from == Screen::Move { String::new() } else { payment.to.clone() };
        self.fields = vec![Secret(to), Secret(amount), Secret(payment.memo.clone()), Secret::default()];
        (self.screen, self.failure) = (self.from, None);
    }

    /// The passphrase field of a review, and under it the refusal of a wrong one.
    fn passphrase(&self) -> Element<'_, Message> {
        let wrong = self.failure.as_ref().is_some_and(|refusal| refusal.code == "passphrase");
        column![entry(word("send.passphrase"), 3, &self.fields[3], true)]
            .push(wrong.then(|| text(word("send.passphrase.wrong")).color(style::WARN)))
            .spacing(8)
            .into()
    }

    /// Whether the payment on screen was refused for too few relays: sent on, it would reach the node tied to this
    /// computer's address.
    fn unrelayed(&self) -> bool {
        self.failure.as_ref().is_some_and(|refusal| refusal.code == "relays")
    }

    /// Proves and sends the payment in the fields, or again the one refused; with `direct`, to the node itself, the
    /// person having agreed it may see this computer's address.
    fn pay(&mut self, direct: bool) -> Task<Message> {
        let payment = if self.screen == Screen::Failed { Some(self.payment.0.clone()) } else { self.payment() };
        let ready = self.screen == Screen::Failed || self.refused().is_none();
        let (Some(payment), Some(service)) = (payment.filter(|_| ready), self.service.clone()) else {
            return Task::none();
        };
        if self.fields[3].0.is_empty() {
            return Task::none();
        }
        // The passphrase goes to the service for this payment alone, and its field empties at once.
        let passphrase = std::mem::take(&mut self.fields[3]);
        if self.screen != Screen::Failed {
            (self.from, self.paid) = (self.screen, self.fee(&payment));
        }
        (self.payment, self.screen, self.failure) = ((payment.clone(), 0), Screen::Sending, None);
        let paid = Task::perform(
            off(move || {
                let sent = (payment.to.as_str(), payment.amount, payment.memo.as_str());
                wallet::pay(&service, &passphrase, sent, payment.shield, direct)
            }),
            Message::Paid,
        );
        Task::batch([paid, second()])
    }

    /// Empties the fields.
    fn clear(&mut self) {
        self.fields = vec![Secret::default(); 4];
    }

    /// Whether the review's button sends: a payment the form makes, not refused, and the passphrase typed.
    fn sendable(&self, made: bool) -> bool {
        made && self.refused().is_none() && !self.fields[3].0.is_empty()
    }

    /// The review's line when older notes move first (protocol 15): they go just before the payment, and the time
    /// links them to it.
    fn moves_first(&self) -> Option<Element<'_, Message>> {
        (self.moves > 0).then(|| note(&said("send.moves", &[("n", &self.moves.to_string())])))
    }

    fn view(&self) -> Element<'_, Message> {
        match self.screen {
            Screen::Home
            | Screen::Receive
            | Screen::Send
            | Screen::Move
            | Screen::Activity
            | Screen::Node
            | Screen::Network
            | Screen::Sending
            | Screen::Sent
            | Screen::Failed => self.opened(),
            Screen::Locked => self.locked(),
            _ => self.first(),
        }
    }

    /// The locked wallet: the mark, the passphrase and Open, in the middle of the window.
    fn locked(&self) -> Element<'_, Message> {
        let open = button(text(word("locked.open")).width(Length::Fill).align_x(Alignment::Center))
            .style(style::act)
            .padding([14, 24])
            .width(Length::Fill)
            .on_press_maybe(self.busy.is_none().then_some(Message::Next));
        let page = column![
            icon::mark(56.0),
            text(word("locked.title")).size(26).color(style::HEAD),
            text(word("locked.lead")).color(style::MUTED),
        ]
        .push(container(entry(word("first.pass.one"), 0, &self.fields[0], true)).padding(padding::top(12)))
        .push(self.error.clone().map(|error| text(error).color(style::WARN)))
        .push(open)
        .push(text(word("locked.node")).size(13).color(style::DIM).align_x(Alignment::Center))
        .spacing(16)
        .align_x(Alignment::Center)
        .max_width(408);
        let page = column![mark(), container(page).center_x(Length::Fill).padding(padding::top(56))];
        container(page.padding([24, 32])).width(Length::Fill).height(Length::Fill).into()
    }

    /// A first-run screen: one question a page, under the coin's mark.
    fn first(&self) -> Element<'_, Message> {
        let (title, lead, body, step): (&str, &str, Element<'_, Message>, usize) = match self.screen {
            Screen::Setup => {
                let body = column![
                    choice(self.new, true, "first.wallet.new", "first.wallet.new.text"),
                    choice(!self.new, false, "first.wallet.restore", "first.wallet.restore.text"),
                ];
                (word("first.wallet.title"), word("first.wallet.lead"), body.spacing(12).into(), 1)
            }
            Screen::Words => (word("first.words.title"), word("first.words.lead"), self.words_shown(), 1),
            Screen::Check => {
                let fields = CHECKED.iter().enumerate().map(|(at, n)| {
                    entry(&said("first.check.word", &[("n", &n.to_string())]), at, &self.fields[at], false)
                });
                let body = Column::with_children(fields).push(note(word("first.check.again"))).spacing(16);
                (word("first.check.title"), word("first.check.lead"), body.into(), 1)
            }
            Screen::Restore => {
                let body = entry(word("first.restore.type"), 0, &self.fields[0], true);
                (word("first.restore.title"), word("first.restore.lead"), body, 1)
            }
            Screen::Passphrase => {
                let folder = format!("{}: {}", word("first.pass.folder"), self.folder.display());
                let body = column![
                    entry(word("first.pass.one"), 0, &self.fields[0], true),
                    entry(word("first.pass.two"), 1, &self.fields[1], true),
                    note(word("first.pass.note")),
                    note(&folder),
                ];
                (word("first.pass.title"), word("first.pass.lead"), body.spacing(16).into(), 2)
            }
            _ => (word("first.pass.title"), word("first.pass.lead"), column![].into(), 0),
        };
        let go = match self.screen {
            Screen::Setup | Screen::Words => "first.continue",
            Screen::Check => "first.check.go",
            Screen::Restore => "first.restore.go",
            _ => "first.pass.go",
        };
        let back = (!matches!(self.screen, Screen::Setup | Screen::Locked))
            .then(|| button(text(word("first.back"))).style(style::plain).padding([10, 18]).on_press(Message::Back));
        let ready = (self.busy.is_none() && (self.screen != Screen::Words || self.written)).then_some(Message::Next);
        let next = row![]
            .push(back)
            .push(space().width(Length::Fill))
            .push(button(text(word(go))).style(style::act).padding([14, 24]).on_press_maybe(ready))
            .align_y(Alignment::Center);
        let step = (step > 0).then(|| format!("{} {step} {} 2", word("first.step"), word("first.of")));
        let page = column![]
            .push(step.map(|step| text(step).font(style::MONO).size(11).color(style::DIM)))
            .push(text(title).size(32).color(style::HEAD))
            .push(text(lead).size(16).color(style::MUTED))
            .push(body)
            .push(self.error.clone().map(|error| text(error).color(style::WARN)))
            .push(next)
            .spacing(24)
            .max_width(704);
        let page = column![mark(), container(scrollable(page)).center_x(Length::Fill)].spacing(40).padding([24, 32]);
        container(page).width(Length::Fill).height(Length::Fill).into()
    }

    /// The new wallet's 24 words in four columns, the warning, and the box to tick.
    fn words_shown(&self) -> Element<'_, Message> {
        let words: Vec<&str> = self.words.0.split_whitespace().collect();
        let rows = words.chunks(4).enumerate().map(|(r, four)| {
            let cells = four.iter().enumerate().map(|(c, shown)| {
                let cell = row![
                    text(format!("{:>2}", r * 4 + c + 1)).font(style::MONO).size(11).color(style::DIM),
                    text((*shown).to_owned()).font(style::MONO).size(14),
                ]
                .spacing(10)
                .align_y(Alignment::Center);
                container(cell).style(style::card).padding([12, 14]).width(Length::Fill).into()
            });
            Row::with_children(cells).spacing(8).into()
        });
        let tick = checkbox(self.written).label(word("first.words.done")).on_toggle(Message::Written);
        column![Column::with_children(rows).spacing(8), note(word("first.words.warning")), tick].spacing(20).into()
    }

    /// The app once open: the side list of screens, then the screen under its title and the buttons every screen
    /// has.
    fn opened(&self) -> Element<'_, Message> {
        let entry = |screen: Screen, name: &'static str, drawn: &'static str| {
            let current = self.screen == screen || screen == self.from && self.paying();
            let colour = if current { style::INK } else { style::MUTED };
            button(row![icon(drawn, 18.0, colour), text(word(name))].spacing(12).align_y(Alignment::Center))
                .style(style::nav(current))
                .padding([8, 11])
                .width(Length::Fill)
                .on_press(Message::Go(screen))
        };
        let group = |name: &'static str| container(cap(name)).padding(padding::top(16).left(12).bottom(6));
        // How the wallet stands with the chain, on every screen.
        let (state, lit) = match self.chain {
            Chain::Reading(_) => ("state.catching_up", style::DIM),
            Chain::Read(_) => ("state.up_to_date", style::GREEN),
            Chain::Unreachable => ("state.unreachable", style::WARN),
        };
        let quiet = |said: String| text(said).size(13).color(style::DIM);
        let block = match self.chain {
            Chain::Read(height) | Chain::Reading(Some(height)) => {
                Some(quiet(format!("{} {}", word("state.block"), grouped(height))))
            }
            _ => None,
        };
        let relays = self.folder.join("store").with_extension("relays").exists();
        let relays = (relays && block.is_some()).then(|| quiet(word("state.relays").to_owned()));
        let state = column![
            row![container(space()).width(8).height(8).style(style::fill(lit)), text(word(state)).size(13)]
                .spacing(8)
                .align_y(Alignment::Center),
        ]
        .push(block)
        .push(relays)
        .push(quiet(word("state.network.test").to_owned()))
        .spacing(6)
        .padding(padding::top(16).left(12));
        let side = column![
            container(mark()).padding(padding::left(12).bottom(8)),
            group("nav.group.wallet"),
            entry(Screen::Home, "nav.home", "home"),
            entry(Screen::Send, "nav.send", "up"),
            entry(Screen::Receive, "nav.receive", "down"),
            entry(Screen::Move, "nav.move", "swap"),
            entry(Screen::Activity, "nav.activity", "list"),
            group("nav.group.app"),
            entry(Screen::Network, "nav.network", "route"),
            group("nav.group.node"),
            entry(Screen::Node, if self.node.0.is_some() { "nav.node" } else { "nav.run" }, "power"),
            space().height(Length::Fill),
            container(space()).width(Length::Fill).height(1).style(style::fill(style::LINE)),
            state,
        ]
        .spacing(2)
        .padding(padding::top(24).left(12).right(12).bottom(20));
        let round = |drawn: &'static str, pressed: Message| {
            button(icon(drawn, 18.0, style::INK)).style(style::plain).width(40).height(40).padding(10).on_press(pressed)
        };
        let title = match if self.paying() { self.from } else { self.screen } {
            Screen::Send => "nav.send",
            Screen::Receive => "nav.receive",
            Screen::Move => "move.title",
            Screen::Activity => "nav.activity",
            Screen::Node if self.node.0.is_some() => "nav.node",
            Screen::Node => "nav.run",
            Screen::Network => "nav.network",
            _ => "nav.home",
        };
        let head = row![
            text(word(title)).size(24).color(style::HEAD).width(Length::Fill),
            round("eye", Message::Hide),
            round("lock", Message::Lock),
        ]
        .spacing(12)
        .height(84)
        .align_y(Alignment::Center);
        let screen = match self.screen {
            Screen::Receive => self.receive(),
            Screen::Send => self.send(),
            Screen::Move => self.moving(),
            Screen::Activity => self.listed(),
            Screen::Node => self.running(),
            Screen::Network => self.network(),
            Screen::Sending | Screen::Sent | Screen::Failed => self.sending(),
            _ => self.home(),
        };
        let failed = self.screen == Screen::Failed;
        let error = self.error.clone().filter(|_| !failed).map(|error| text(error).color(style::WARN));
        let screen = column![head, column![screen].push(error).spacing(24)].max_width(1080);
        row![
            container(side).style(style::side).width(232).height(Length::Fill),
            container(scrollable(screen.padding(padding::left(40).right(40).bottom(40)))).width(Length::Fill),
        ]
        .into()
    }

    /// Send: the payment's fields, and beside them its review with the button that sends it.
    fn send(&self) -> Element<'_, Message> {
        let to = self.fields[0].0.trim();
        let public = wallet::public(to);
        let label = |name: &'static str| cap(name);
        let field = |at: usize, hint: &'static str| {
            text_input(hint, &self.fields[at].0)
                .on_input(move |typed| Message::Typed(at, Secret(typed)))
                .on_submit(Message::Next)
                .style(style::field)
                .padding([12, 14])
        };
        let small = |name: &'static str, message: Message| {
            button(text(word(name)).size(13)).style(style::plain).padding([6, 12]).on_press(message)
        };
        let typed = wallet::units(&self.fields[1].0);
        let short_of =
            self.available().filter(|have| typed.is_some_and(|amount| amount.saturating_add(wallet::FEE) > *have));
        let available = self.available().map(|have| format!("{} {}", wallet::coins(have), word("send.available")));
        let optional = text(word("send.optional")).size(13).color(style::DIM);
        let form = column![
            column![
                row![label("send.to"), space().width(Length::Fill), small("send.paste", Message::Paste)]
                    .align_y(Alignment::Center),
                field(0, word("send.to.hint")).font(style::MONO),
            ]
            .spacing(8),
            column![
                row![label("send.amount"), space().width(Length::Fill)]
                    .push(available.map(|available| text(available).size(13).color(style::DIM)))
                    .align_y(Alignment::Center)
                    .spacing(12),
                row![field(1, ""), text(word("unit.nlz")).color(style::DIM), small("send.all", Message::All)]
                    .spacing(12)
                    .align_y(Alignment::Center),
            ]
            .push(short_of.map(|have| {
                let nlz = |units: u64| format!("{} {}", wallet::coins(units), word("unit.nlz"));
                text(said("send.error.short", &[("have", &nlz(have)), ("fee", &nlz(wallet::MOST))])).color(style::WARN)
            }))
            .spacing(8),
        ]
        .push((!public).then(|| {
            column![row![label("send.memo"), space().width(Length::Fill), optional], field(2, word("send.memo.hint")),]
                .spacing(8)
        }))
        .push(
            public.then(|| {
                column![text(word("send.public")).color(style::HEAD), note(word("send.public.note"))].spacing(4)
            }),
        )
        .spacing(24);
        let payment = self.payment();
        let kind = if public { "balance.public" } else { "balance.private" };
        let amount = |units: Option<u64>| {
            units.map_or_else(String::new, |units| format!("{} {}", wallet::coins(units), word("unit.nlz")))
        };
        // The fee is the wallet's once it has said it; until then the most it can be.
        let fee = payment.as_ref().and_then(|payment| self.fee(payment));
        let total = |fee: u64| typed.and_then(|typed| typed.checked_add(fee));
        let up_to = |units| said("send.fee.most", &[("fee", &amount(Some(units)))]);
        let (fee, total) = if let Some(fee) = fee {
            (amount(Some(fee)), amount(total(fee)))
        } else {
            (up_to(wallet::MOST), total(wallet::MOST).map_or_else(String::new, up_to))
        };
        let refused = self.refused();
        let review = column![
            cap("send.review"),
            line("send.to", short(to)),
            line("send.amount", amount(typed)),
            line("send.fee", fee),
            line("send.total", total),
            line("send.kind", word(kind).to_owned()),
            line("send.wait", word("send.wait.private").to_owned()),
        ]
        .push(self.moves_first())
        .push(self.passphrase())
        .push(
            button(text(word("nav.send")))
                .style(style::act)
                .padding([14, 24])
                .width(Length::Fill)
                .on_press_maybe(self.sendable(payment.is_some()).then_some(Message::Next)),
        )
        .push(refused.map(|refused| text(refused.to_owned()).size(13).color(style::WARN)))
        .push(payment.is_none().then(|| note(word("send.review.fix"))))
        .spacing(14);
        column![
            row![
                container(form).style(style::card).padding(24).width(Length::FillPortion(3)),
                container(review).style(style::card).padding(24).width(Length::FillPortion(2)),
            ]
            .spacing(24),
        ]
        .spacing(24)
        .into()
    }

    /// Why a payment was refused, and the passphrase to send it again.
    fn why(&self) -> Column<'_, Message> {
        let pass = self.passphrase();
        if self.unrelayed() {
            return column![note(word("failed.direct.note")), pass].spacing(16);
        }
        let why = self.failure.as_ref().map(|refusal| refusal.message.clone());
        column![]
            .push(why.map(|why| text(why).font(style::MONO).size(13).color(style::WARN)))
            .push(note(word("failed.why")))
            .push(pass)
            .spacing(8)
    }

    /// A payment on its way, sent, or refused: its steps, what to do next, and the payment.
    fn sending(&self) -> Element<'_, Message> {
        let ((payment, seconds), fee) = (&self.payment, self.paid);
        let (title, lead) = match self.screen {
            Screen::Sending => (format!("{} {}", word("send.progress"), clock(*seconds)), word("send.keep_open")),
            Screen::Sent => (word("sent.title").to_owned(), word("sent.lead")),
            _ if self.unrelayed() => (word("failed.title").to_owned(), word("failed.relays.lead")),
            _ => (word("failed.title").to_owned(), word("failed.lead")),
        };
        // The wallet program gets the payment ready, proves it and sends it in one run: the first step is done once
        // it runs, the next two once it answers.
        let done = if self.screen == Screen::Sent { 3 } else { 1 };
        let steps = [
            ("send.step.one", String::new()),
            (
                "send.step.two",
                if self.screen == Screen::Sent { clock(*seconds) } else { word("send.wait.private").to_owned() },
            ),
            ("send.step.three", String::new()),
            ("send.step.four", String::new()),
        ];
        let steps = steps.into_iter().enumerate().map(|(at, (name, time))| {
            let (mark, colour) = match at.cmp(&done) {
                std::cmp::Ordering::Less => ("\u{25cf}", style::GREEN),
                std::cmp::Ordering::Equal if self.screen == Screen::Failed => ("\u{25cf}", style::WARN),
                std::cmp::Ordering::Equal => ("\u{25cf}", style::INK),
                std::cmp::Ordering::Greater => ("\u{25cb}", style::DIM),
            };
            let name = if at == done && self.screen == Screen::Failed { "failed.step" } else { name };
            let time = if at == done && self.screen == Screen::Failed { String::new() } else { time };
            row![
                text(mark).color(colour).width(16),
                text(word(name)).width(Length::Fill),
                text(time).size(13).color(style::DIM)
            ]
            .spacing(12)
            .into()
        });
        let amount = format!("{} {}", wallet::coins(payment.amount), word("unit.nlz"));
        // Sent again, a payment takes the passphrase again.
        let typed = (!self.fields[3].0.is_empty()).then_some(());
        let again = || {
            button(text(word("failed.again")))
                .style(style::act)
                .padding([12, 20])
                .on_press_maybe(typed.map(|()| Message::Next))
        };
        let next = match self.screen {
            Screen::Sent => Some(row![
                button(text(word("sent.another"))).style(style::act).padding([12, 20]).on_press(Message::Go(self.from))
            ]),
            // Too few relays: sent to the node unhidden only when the person asks, for this payment alone.
            Screen::Failed if self.unrelayed() => Some(
                row![
                    again(),
                    button(text(word("failed.direct")))
                        .style(style::plain)
                        .padding([12, 20])
                        .on_press_maybe(typed.map(|()| Message::Direct)),
                ]
                .spacing(12),
            ),
            Screen::Failed => Some(
                row![
                    again(),
                    button(text(word("failed.change"))).style(style::plain).padding([12, 20]).on_press(Message::Change),
                ]
                .spacing(12),
            ),
            _ => None,
        };
        let refused = (self.screen == Screen::Failed).then(|| self.why());
        let progress = column![
            text(title).size(24).color(style::HEAD),
            text(lead).color(style::MUTED),
            text(amount).size(34).color(style::HEAD),
            Column::with_children(steps).spacing(12),
        ]
        .push(refused)
        .push(next)
        .spacing(20);
        // A move into the private balance has no address: the balance it lands in stands for one.
        let to = if payment.shield { word(payment.into()).to_owned() } else { short(&payment.to) };
        let most = || said("send.fee.most", &[("fee", &wallet::coins(payment.most()))]);
        let card = column![
            text(word("send.payment")).size(17).color(style::HEAD),
            line("send.to", to),
            line("send.amount", wallet::coins(payment.amount)),
            line("send.fee", fee.map_or_else(most, wallet::coins)),
            line("send.kind", word(payment.into()).to_owned()),
        ]
        .push((!payment.memo.is_empty()).then(|| line("send.memo", payment.memo.clone())))
        .spacing(14);
        row![
            container(progress).style(style::card).padding(24).width(Length::FillPortion(3)),
            container(card).style(style::card).padding(24).width(Length::FillPortion(2)),
        ]
        .spacing(24)
        .into()
    }

    /// Move: which way, the amount from one balance, what the other holds, what others can see, and the review.
    fn moving(&self) -> Element<'_, Message> {
        let (from, to, seen) = if self.shielding {
            ("balance.public", "balance.private", "move.shield.seen")
        } else {
            ("balance.private", "balance.public", "move.unshield.seen")
        };
        let nlz = |units: u64| format!("{} {}", wallet::coins(units), word("unit.nlz"));
        let way = |shielding: bool, name: &'static str| {
            button(text(word(name)))
                .style(style::seg(self.shielding == shielding))
                .padding([7, 18])
                .on_press(Message::Direction(shielding))
        };
        let (private, public) = self.balances.clone().unwrap_or_default();
        let holds = format!("{} {}", word("move.holds"), if self.shielding { private } else { public });
        let available = self.available().map(|have| format!("{} {}", wallet::coins(have), word("send.available")));
        let small = |said: String| text(said.to_uppercase()).font(style::MONO).size(11).color(style::DIM);
        let side = |drawn: &'static str, name: &'static str| {
            container(row![icon(drawn, 16.0, style::INK), text(word(name))].spacing(8).align_y(Alignment::Center))
                .style(style::pill)
                .padding([8, 14])
        };
        let unit = || text(word("unit.nlz")).color(style::DIM);
        let amount = text_input("0", &self.fields[1].0)
            .on_input(|typed| Message::Typed(1, Secret(typed)))
            .on_submit(Message::Next)
            .style(style::bare)
            .size(24)
            .align_x(Alignment::End)
            .width(220);
        let all = button(text(word("send.all")).size(13)).style(style::plain).padding([6, 14]).on_press(Message::All);
        let (leaves, arrives) = if self.shielding { ("globe", "shield") } else { ("shield", "globe") };
        let from_half = column![
            row![cap("move.from"), space().width(Length::Fill)].push(available.map(small)),
            row![side(leaves, from), space().width(Length::Fill), amount, unit()]
                .spacing(12)
                .align_y(Alignment::Center),
            row![space().width(Length::Fill), all],
        ]
        .spacing(12);
        let arriving = if self.fields[1].0.is_empty() { "0" } else { &self.fields[1].0 };
        let to_half = column![
            row![cap("move.to"), space().width(Length::Fill), small(holds)],
            row![side(arrives, to), space().width(Length::Fill), text(arriving).size(24).color(style::DIM), unit()]
                .spacing(12)
                .align_y(Alignment::Center),
        ]
        .spacing(12);
        let rule = || container(space()).style(style::fill(style::EDGE)).height(1).width(Length::Fill);
        let down = container(icon("down", 14.0, style::DIM)).style(style::ring).center_x(28).center_y(28);
        let pair = column![
            container(from_half).padding(24),
            row![rule(), down, rule()].align_y(Alignment::Center),
            container(to_half).padding(24),
        ];
        let form = column![
            container(row![way(true, "move.shield"), way(false, "move.unshield")]).style(style::track).padding(3),
            container(pair).style(style::card),
            row![icon("eye", 16.0, style::DIM), column![note(word(seen)), note(word("move.linked"))].spacing(8)]
                .spacing(10),
        ]
        .spacing(20);
        let payment = self.payment();
        let typed = wallet::units(&self.fields[1].0);
        let fee = payment.as_ref().and_then(|payment| self.fee(payment)).map_or_else(
            || {
                let most = if self.shielding { wallet::SHIELD_MOST } else { wallet::MOST };
                said("send.fee.most", &[("fee", &nlz(most))])
            },
            nlz,
        );
        let refused = self.refused();
        let review = column![
            cap("send.review"),
            line("move.from", word(from).to_owned()),
            line("move.to", word(to).to_owned()),
            line("send.amount", typed.map_or_else(String::new, nlz)),
            line("send.fee", fee),
            line("send.wait", word("send.wait.private").to_owned()),
        ]
        .push(self.moves_first())
        .push(self.passphrase())
        .push(
            button(text(word("nav.move")))
                .style(style::act)
                .padding([14, 24])
                .width(Length::Fill)
                .on_press_maybe(self.sendable(payment.is_some()).then_some(Message::Next)),
        )
        .push(refused.map(|refused| text(refused.to_owned()).size(13).color(style::WARN)))
        .push(payment.is_none().then(|| note(word("send.review.fix"))))
        .spacing(14);
        column![
            row![
                container(form).width(Length::FillPortion(3)),
                container(review).style(style::card).padding(24).width(Length::FillPortion(2)),
            ]
            .spacing(24),
        ]
        .spacing(24)
        .into()
    }

    /// Activity: the lines, filtered, each its kind, block, state and amount; the one opened beside them.
    fn listed(&self) -> Element<'_, Message> {
        let (entries, shown, picked) = &self.activity;
        let tab = |which: Shown, name: &'static str| {
            button(text(word(name))).style(style::seg(*shown == which)).padding([7, 18]).on_press(Message::Show(which))
        };
        let tabs = row![
            tab(Shown::All, "activity.all"),
            tab(Shown::In, "activity.in"),
            tab(Shown::Out, "activity.out"),
            tab(Shown::Waiting, "activity.state.waiting"),
        ];
        let tabs = container(tabs).style(style::track).padding(3);
        let signed = |entry: &wallet::Entry| {
            format!("{}{}", if entry.came { "+" } else { "\u{2212}" }, wallet::coins(entry.amount))
        };
        let when = |entry: &wallet::Entry| {
            entry.block.map_or_else(String::new, |block| format!("{} {block}", word("activity.block")))
        };
        let state =
            |entry: &wallet::Entry| word(if entry.mined { "activity.state.mined" } else { "activity.state.waiting" });
        let head = |name: &'static str| cap(name);
        let lines = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| match shown {
                Shown::All => true,
                Shown::In => entry.came,
                Shown::Out => !entry.came,
                Shown::Waiting => !entry.mined,
            })
            .map(|(at, entry)| {
                let lit = if entry.came { style::GREEN } else { style::DIM };
                let ring = container(icon(drawn(entry), 18.0, lit)).style(style::ring).center_x(40).center_y(40);
                let pill =
                    container(text(state(entry)).size(12).color(if entry.mined { style::DIM } else { style::INK }))
                        .style(style::pill)
                        .padding([2, 10]);
                let line = row![
                    row![ring, column![text(word(entry.kind)), text(entry.memo.clone()).size(13).color(style::DIM)]]
                        .spacing(16)
                        .align_y(Alignment::Center)
                        .width(Length::FillPortion(3)),
                    text(when(entry)).width(Length::FillPortion(2)),
                    container(pill).width(Length::FillPortion(2)),
                    text(self.amount(signed(entry))).color(if entry.came { style::GREEN } else { style::INK }),
                ]
                .align_y(Alignment::Center)
                .spacing(12);
                button(line)
                    .style(style::nav(*picked == Some(at)))
                    .padding([10, 12])
                    .width(Length::Fill)
                    .on_press(Message::Pick(at))
                    .into()
            });
        let list = column![
            tabs,
            row![
                head("activity.detail").width(Length::FillPortion(3)),
                head("activity.col.when").width(Length::FillPortion(2)),
                head("activity.col.state").width(Length::FillPortion(2)),
                head("send.amount"),
            ]
            .padding([0, 12])
            .spacing(12),
            Column::with_children(lines).spacing(4),
        ]
        .spacing(16);
        let opened = picked.and_then(|at| entries.get(at)).map(|entry| {
            container(
                column![
                    text(word("activity.detail")).size(17).color(style::HEAD),
                    text(format!("{} {}", signed(entry), word("unit.nlz"))).size(28).color(style::HEAD),
                    line("send.kind", word(entry.kind).to_owned()),
                ]
                // What came in is a note, so in the private balance; what went out, the wallet's list does not say
                // from which balance.
                .push(entry.came.then(|| line("activity.detail.into", word("balance.private").to_owned())))
                .push(line("send.memo", entry.memo.clone()))
                .push(line("activity.block", entry.block.map_or_else(String::new, |block| block.to_string())))
                .spacing(14),
            )
            .style(style::card)
            .padding(24)
            .width(Length::FillPortion(2))
        });
        column![
            row![container(list).style(style::card).padding(24).width(Length::FillPortion(3))].push(opened).spacing(24),
        ]
        .spacing(24)
        .into()
    }

    /// Run a node: while none runs, what one is and the choice to start it; while one runs, what its log says and
    /// the button that stops it.
    fn running(&self) -> Element<'_, Message> {
        let (child, mine, seen) = &self.node;
        let reward = format!("{} {}", wallet::coins(node::REWARD), word("unit.nlz"));
        if child.is_some() {
            let stat = |name: &'static str, value: Option<u64>, note: String| {
                let value = value.map_or_else(|| "\u{2026}".to_owned(), |value| value.to_string());
                container(
                    column![cap(name), text(value).size(28).color(style::HEAD), text(note).size(13).color(style::DIM),]
                        .spacing(6),
                )
                .style(style::card)
                .padding(20)
                .width(Length::Fill)
            };
            let stats = row![
                stat("node.height", seen.height, String::new()),
                stat("node.peers", seen.peers, word("node.peers.note").to_owned()),
            ]
            .push(mine.then(|| stat("node.rate", seen.rate, word("mining.unit").to_owned())))
            .push(mine.then(|| stat("mining.found", Some(seen.found), String::new())))
            .spacing(16);
            let stop = button(text(word("node.stop"))).style(style::plain).padding([12, 20]).on_press(Message::Stop);
            let mining = self.node.1.then(|| note(word("node.stop.note")));
            return column![stats, row![stop].push(mining).spacing(16).align_y(Alignment::Center)].spacing(24).into();
        }
        let point = |title: &'static str, line: String| {
            column![text(word(title)).color(style::HEAD), text(line).size(13).color(style::MUTED)].spacing(4)
        };
        let about = column![
            text(word("run.is_off")).size(17).color(style::HEAD),
            note(word("run.is_off.text")),
            point("run.node", word("run.node.text").to_owned()),
            point("run.mine", said("run.mine.text", &[("reward", &reward)])),
        ]
        .spacing(16);
        let role = |chosen: bool, mines: bool, title: &'static str, line: String| {
            button(column![text(word(title)).color(style::HEAD), text(line).size(13).color(style::MUTED)].spacing(4))
                .style(style::choice(chosen))
                .padding([16, 20])
                .width(Length::Fill)
                .on_press(Message::Mine(mines))
        };
        let ask = column![
            text(word("run.ask.title")).size(17).color(style::HEAD),
            role(!mine, false, "first.role.node", word("first.role.node.text").to_owned()),
            role(*mine, true, "first.role.miner", said("first.role.miner.text", &[("reward", &reward)])),
        ]
        .push(mine.then(|| {
            column![
                cap("settings.rewards"),
                text(word("balance.private")).color(style::HEAD),
                note(word("first.rewards.private.text")),
            ]
            .spacing(4)
        }))
        .push(button(text(word("run.ask.yes"))).style(style::act).padding([14, 24]).on_press(Message::Start))
        .spacing(16);
        column![
            row![
                container(about).style(style::card).padding(24).width(Length::FillPortion(3)),
                container(ask).style(style::card).padding(24).width(Length::FillPortion(2)),
            ]
            .spacing(24),
        ]
        .spacing(24)
        .into()
    }

    /// The private network: whether it is on, the button that opens a browser through it, how to point other
    /// programs at it, and what it is now.
    fn network(&self) -> Element<'_, Message> {
        let private = &self.private;
        let (title, lead) = match (&private.proxy, private.stuck) {
            (Some(_), _) => ("network.is_on", "network.is_on.text"),
            (None, true) => ("network.stuck", "network.stuck.text"),
            (None, false) => ("network.is_off", "network.is_off.text"),
        };
        // Once on, the browser is open: the router opens one as it connects.
        let open = private.proxy.is_none().then(|| {
            let name = if private.stuck { "network.stuck.again" } else { "network.open" };
            let ready = private.child.is_none().then_some(Message::Private);
            column![
                button(text(word(name))).style(style::act).padding([14, 24]).on_press_maybe(ready),
                note(word("network.open.note.off")),
            ]
            .spacing(8)
        });
        let stuck =
            private.stuck.then(|| column![note(word("network.stuck.one")), note(word("network.stuck.two"))].spacing(4));
        let state = column![text(word(title)).size(17).color(style::HEAD), note(word(lead))]
            .push(open)
            .push(stuck)
            .push(private.no_browser.clone().map(|why| text(why).font(style::MONO).size(13).color(style::WARN)))
            .spacing(16);
        let address = private.proxy.clone().unwrap_or_else(|| router::PROXY.to_owned());
        let copy = button(text(word("network.copy"))).style(style::plain).padding([8, 16]);
        let other = column![
            text(word("network.browser")).size(17).color(style::HEAD),
            text(word("network.step.two")),
            row![text(address.clone()).font(style::MONO), copy.on_press(Message::Copy(address))]
                .spacing(16)
                .align_y(Alignment::Center),
            text(word("network.step.three")),
            note(word("network.step.three.text")),
        ]
        .spacing(12);
        let shown = private.proxy.clone().unwrap_or_else(|| word("network.fact.off").to_owned());
        let facts =
            column![text(word("network.facts")).size(17).color(style::HEAD), line("network.fact.address", shown)]
                .push(private.exit.as_deref().map(|exit| line("network.hop.exit", short(exit))))
                .push(note(word("network.note")))
                .spacing(14);
        let card = |inside| container(inside).style(style::card).padding(24).width(Length::Fill);
        column![
            row![
                column![card(state), card(other)].spacing(24).width(Length::FillPortion(3)),
                container(facts).style(style::card).padding(24).width(Length::FillPortion(2)),
            ]
            .spacing(24),
        ]
        .spacing(24)
        .into()
    }

    /// Home: the private balance and the public one.
    fn home(&self) -> Element<'_, Message> {
        // Nothing is known of them until the chain is read.
        let unread = || ("\u{2026}".to_owned(), "\u{2026}".to_owned());
        let (private, public) = self.balances.clone().unwrap_or_else(unread);
        let state = match self.chain {
            Chain::Reading(_) if self.balances.is_none() => Some(note(word("home.reading"))),
            Chain::Unreachable => Some(note(word("home.unreachable"))),
            _ => None,
        };
        // A reward is in no balance until it matures: a miner sees it here from the block that found it.
        let mining = self
            .mining
            .as_ref()
            .map(|(amount, at)| said("home.mining", &[("amount", amount), ("block", &at.to_string())]));
        // Coins in a pool too old to spend from are in no balance: said here, or they would seem lost.
        let older = self.older.as_ref().map(|older| said("home.older", &[("amount", older)]));
        let mining = match (mining, older) {
            (Some(mining), Some(older)) => Some(format!("{mining}\n{older}")),
            (mining, older) => mining.or(older),
        };
        let balance = |label, drawn, amount: String, said, mining: Option<String>| {
            let shown = column![
                row![cap(label).width(Length::Fill), icon(drawn, 18.0, style::INK)],
                row![
                    icon::mark(30.0),
                    text(self.amount(amount)).size(40).color(style::HEAD),
                    text(word("unit.nlz")).size(20).color(style::DIM),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                text(word(said)).size(13).color(style::DIM),
            ];
            let mining = mining.map(|mining| text(mining).size(13).color(style::HEAD));
            container(shown.push(mining).spacing(20)).style(style::card).padding(24).width(Length::Fill)
        };
        let both = row![
            balance("home.private", "shield", private, "home.private.note", mining),
            balance("home.public", "globe", public, "home.public.note", None),
        ];
        let tile = |screen: Screen, name: &'static str, drawn: &'static str| {
            let shown = row![icon(drawn, 20.0, style::GREEN), text(word(name))].spacing(12).align_y(Alignment::Center);
            button(container(shown).center_x(Length::Fill).center_y(Length::Fill))
                .style(style::tile)
                .width(Length::Fill)
                .height(64)
                .on_press(Message::Go(screen))
        };
        let tiles = row![
            tile(Screen::Send, "nav.send", "up"),
            tile(Screen::Receive, "nav.receive", "down"),
            tile(Screen::Move, "nav.move", "swap"),
        ];
        let recent = (!self.activity.0.is_empty()).then(|| {
            let all =
                row![text(word("home.all")), icon("right", 18.0, style::INK)].spacing(8).align_y(Alignment::Center);
            let all = button(all).style(style::plain).padding([9, 18]).on_press(Message::Go(Screen::Activity));
            let above = row![text(word("home.recent")).size(17).color(style::HEAD).width(Length::Fill), all]
                .align_y(Alignment::Center);
            let rule = || container(space()).width(Length::Fill).height(1).style(style::fill(style::LINE)).into();
            let lines = self.activity.0.iter().take(4).map(|entry| self.listing(entry));
            let lines: Vec<Element<'_, Message>> = lines.flat_map(|line| [rule(), line]).skip(1).collect();
            column![above, Column::with_children(lines)].spacing(4)
        });
        column![].push(state).push(both.spacing(24)).push(tiles.spacing(16)).push(recent).spacing(24).into()
    }

    /// A payment as a line of a list: its kind's icon in a ring, what it was with its memo and block, and its amount
    /// over its state.
    fn listing(&self, entry: &wallet::Entry) -> Element<'_, Message> {
        let lit = if entry.came { style::GREEN } else { style::DIM };
        let ring = container(icon(drawn(entry), 18.0, lit)).style(style::ring).center_x(40).center_y(40);
        let block = entry.block.map(|block| format!("{} {}", word("activity.block"), grouped(block)));
        let under: Vec<String> =
            [Some(entry.memo.clone()).filter(|memo| !memo.is_empty()), block].into_iter().flatten().collect();
        let signed = format!("{}{}", if entry.came { "+" } else { "\u{2212}" }, wallet::coins(entry.amount));
        let state = word(if entry.mined { "activity.state.mined" } else { "activity.state.waiting" });
        row![
            ring,
            column![text(word(entry.kind)), text(under.join(" \u{b7} ")).size(13).color(style::DIM)]
                .width(Length::Fill),
            column![
                text(self.amount(signed)).color(if entry.came { style::GREEN } else { style::INK }),
                text(state).size(13).color(if entry.mined { style::DIM } else { style::INK }),
            ]
            .align_x(Alignment::End),
        ]
        .spacing(16)
        .padding([12, 0])
        .align_y(Alignment::Center)
        .into()
    }

    /// An amount as the screen shows it: dots once amounts are hidden.
    fn amount(&self, amount: String) -> String {
        if self.amounts == Amounts::Hidden { "\u{2022}\u{2022}\u{2022}\u{2022}".to_owned() } else { amount }
    }

    /// Receive: the full private address, shortened, and the public one, each with Copy, and the public one's QR
    /// code.
    fn receive(&self) -> Element<'_, Message> {
        let Some((private, public, code)) = &self.addresses else {
            return column![].into();
        };
        let way = |asked: Asked, name: &'static str| {
            let chosen = matches!(self.asked, Asked::Public) == matches!(asked, Asked::Public);
            button(text(word(name))).style(style::seg(chosen)).padding([7, 18]).on_press(Message::Ask(asked))
        };
        let ways = row![way(Asked::Private { full: false }, "balance.private"), way(Asked::Public, "balance.public")];
        let (title, address) = match self.asked {
            Asked::Private { .. } => ("receive.private.title", private),
            Asked::Public => ("receive.public.title", public),
        };
        let code = code.as_ref().filter(|_| self.asked == Asked::Public);
        let code =
            code.map(|code| container(qr_code(code).cell_size(5).style(style::code)).style(style::paper).padding(16));
        let copy = button(row![icon("copy", 16.0, style::BG), text(word("receive.copy"))].spacing(10))
            .style(style::act)
            .padding([12, 22])
            .on_press(Message::Copy(address.clone()));
        let full = match self.asked {
            Asked::Private { full: false } => Some(
                button(text(word("receive.full")))
                    .style(style::plain)
                    .padding([10, 18])
                    .on_press(Message::Ask(Asked::Private { full: true })),
            ),
            _ => None,
        };
        let whole = (self.asked == Asked::Private { full: true }).then(|| {
            text(address.clone()).font(style::MONO).size(12).color(style::MUTED).wrapping(text::Wrapping::Glyph)
        });
        let shown = column![]
            .push(code)
            .push(cap(title))
            .push(text(short(address)).font(style::MONO).size(15))
            .spacing(14)
            .align_x(Alignment::Center);
        let card = column![
            container(ways).style(style::track).padding(3),
            container(shown).center_x(Length::Fill).padding(24),
            row![copy].push(full).spacing(12),
        ]
        .push(whole)
        .push((self.asked == Asked::Public).then(|| note(word("receive.public.note"))))
        .spacing(20);
        container(card).style(style::card).padding(24).max_width(560).into()
    }
}

/// Which of the wallet's addresses Receive shows, and for the private one whether in full.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Asked {
    Private { full: bool },
    Public,
}

/// Runs `work` on a thread of its own and gives its result when done: the wallet program and the timers block,
/// and the executor's few threads must stay free for the rest, the idle check among them.
fn off<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = T> {
    let (done, result) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    async move { result.await.expect("the work's thread ends by sending") }
}

/// The passphrase as a request's field.
fn pass(passphrase: &Secret) -> (&'static str, wallet::Value<'_>) {
    ("passphrase", wallet::Value::Text(&passphrase.0))
}

/// A message with the service's next event. It holds the events alone, so a service the app lets go ends.
fn listen(service: &Service) -> Task<Message> {
    let (run, events) = (service.run, service.events());
    Task::perform(off(move || wallet::event(&events)), move |event| Message::Event(run, event))
}

/// A message to see, in a minute, whether the wallet has sat idle long enough to lock.
fn idle() -> Task<Message> {
    Task::perform(off(move || std::thread::sleep(std::time::Duration::from_secs(60))), |()| Message::Idle)
}

/// A message to read the node's log again, in five seconds.
fn watch() -> Task<Message> {
    Task::perform(off(move || std::thread::sleep(std::time::Duration::from_secs(5))), |()| Message::Watch)
}

/// A message a second from now, to count the seconds a payment is proving.
fn second() -> Task<Message> {
    Task::perform(off(move || std::thread::sleep(std::time::Duration::from_secs(1))), |()| Message::Tick)
}

/// Seconds as minutes and seconds, `0:07`.
fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A labelled line of a payment's card: the label on the left, the value on the right.
fn line<'a>(label: &'static str, value: String) -> Element<'a, Message> {
    row![cap(label).width(Length::Fill), text(value)].spacing(24).align_y(Alignment::Center).into()
}

/// The icon of a payment's kind: an arrow in or out, a shield into the private balance, a globe into the public one.
fn drawn(entry: &wallet::Entry) -> &'static str {
    match entry.kind {
        "activity.kind.shielded" => "shield",
        "activity.kind.unshielded" => "globe",
        _ if entry.came => "down",
        _ => "up",
    }
}

/// A label: small capitals in the mono font, quiet.
fn cap<'a>(name: &'static str) -> iced::widget::Text<'a> {
    text(word(name).to_uppercase()).font(style::MONO).size(11).color(style::DIM)
}

/// A count with its thousands apart, `48,112`.
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let parts: Vec<&str> =
        digits.as_bytes().rchunks(3).rev().map(|part| std::str::from_utf8(part).unwrap_or("")).collect();
    parts.join(",")
}

/// An address cut to its ends, for a card.
fn short(address: &str) -> String {
    let chars: Vec<char> = address.chars().collect();
    if chars.len() <= 20 {
        return address.to_owned();
    }
    format!("{}...{}", chars[..10].iter().collect::<String>(), chars[chars.len() - 6..].iter().collect::<String>())
}

/// The coin's mark: its name in the mono font, `0z` in green.
fn mark<'a>() -> Element<'a, Message> {
    let bold = iced::Font { weight: iced::font::Weight::Semibold, ..style::MONO };
    let name = move |part: &'static str| text(word(part)).font(bold).size(18);
    row![icon::mark(22.0), space().width(9), name("mark.null").color(style::INK), name("mark.0z").color(style::GREEN)]
        .align_y(Alignment::Center)
        .into()
}

/// A choice card on the first screen: its title and what it means, white-edged when chosen.
fn choice<'a>(chosen: bool, new: bool, title: &'static str, line: &'static str) -> Element<'a, Message> {
    let shown = column![text(word(title)).size(17).color(style::HEAD), text(word(line)).color(style::MUTED)];
    button(shown.spacing(4))
        .style(style::choice(chosen))
        .padding([20, 24])
        .width(Length::Fill)
        .on_press(Message::Chosen(new))
        .into()
}

/// A labelled field, hidden as typed if `secret`, whose Enter goes on.
fn entry<'a>(label: &str, at: usize, value: &Secret, secret: bool) -> Element<'a, Message> {
    column![
        text(label.to_uppercase()).font(style::MONO).size(11).color(style::DIM),
        text_input("", &value.0)
            .secure(secret)
            .on_input(move |typed| Message::Typed(at, Secret(typed)))
            .on_submit(Message::Next)
            .style(style::field)
            .padding([12, 14]),
    ]
    .spacing(8)
    .into()
}

/// A quiet sentence under a screen's fields.
fn note<'a>(said: &str) -> Element<'a, Message> {
    text(said.to_owned()).size(13).color(style::MUTED).into()
}

impl Drop for App {
    /// A node the app started stops with it, and so does NLZ Router; `run` still says the node was on, so the next
    /// run starts it again.
    fn drop(&mut self) {
        if let Some(mut child) = self.node.0.take() {
            let _ = child.kill().and_then(|()| child.wait());
        }
        if let Some((mut child, _)) = self.private.child.take() {
            let _ = child.kill().and_then(|()| child.wait());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app on `screen`, with the values a person would see there.
    fn on(screen: Screen) -> App {
        let words = "save caught vehicle fitness daughter cactus change donkey trick special announce sniff rib comfort \
                     trial permit hover lend advance kangaroo convince reward until gravity";
        let public =
            "rnlz1qgjf6pdgdhms0ygxsdscr5pma8s4zsvp2ep4d4u90vp6czlumd0uw8630d9lyzl99u4vs0c5cqg4m2gk7zjk".to_owned();
        App {
            folder: PathBuf::from("data"),
            screen,
            new: true,
            words: Secret(words.to_owned()),
            written: true,
            fields: if matches!(screen, Screen::Send | Screen::Move) {
                vec![Secret(public.clone()), Secret("120".to_owned()), Secret::default(), Secret::default()]
            } else {
                vec![Secret::default(); 4]
            },
            service: None,
            error: (screen == Screen::Check).then(|| said("first.check.wrong", &[("n", "11")])),
            failure: (screen == Screen::Failed)
                .then(|| Refusal { code: "funds".to_owned(), message: "too little".to_owned() }),
            balances: Some(("442.225".to_owned(), "150".to_owned())),
            moves: u64::from(screen == Screen::Send) * 3,
            mining: (screen == Screen::Home).then(|| ("22.5".to_owned(), 806)),
            older: None,
            addresses: Some((
                "nlzt0s5b89ef2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e85d8".to_owned(),
                public.clone(),
                qr_code::Data::new(&public).ok(),
            )),
            payment: (
                Payment {
                    to: "nlzt0s5b89ef2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e85d8".to_owned(),
                    amount: 12_000_000_000,
                    memo: "Thank you for the bikes".to_owned(),
                    shield: false,
                },
                7,
            ),
            paid: (screen == Screen::Sent).then_some(2_000),
            priced: None,
            all: None,
            asked: Asked::Private { full: false },
            shielding: true,
            amounts: Amounts::Shown,
            from: Screen::Send,
            node: (None, true, node::Seen::default()),
            touched: std::time::Instant::now(),
            private: Private {
                proxy: (screen == Screen::Network).then(|| router::PROXY.to_owned()),
                exit: Some("e1184c9a5f7e2b0d9c3a6f8e1b4d7c0a2e5f8b1d4c7a0e3f6b9c2d5e8a1b4c7d".to_owned()),
                ..Private::default()
            },
            chain: if screen == Screen::Failed { Chain::Unreachable } else { Chain::Read(784) },
            busy: None,
            activity: (
                wallet::entries(
                    &rpc::parse(
                        r#"{"items":[
                        {"kind":"received","amount":31000000000,"fee":0,"height":12,"memo":"Rent, December","state":"mined"},
                        {"kind":"sent","amount":250000000,"fee":1000,"height":null,"memo":"","state":"waiting","to":"9f2c"},
                        {"kind":"mined","amount":2500000000,"fee":0,"height":4,"memo":"","state":"waiting","ripens_at":24},
                        {"kind":"sent","amount":12000000000,"fee":1000,"height":31,"memo":"Thank you for the bikes","state":"mined","to":"9f2c"}]}"#,
                    )
                    .expect("JSON"),
                    "tnlz1home",
                ),
                Shown::All,
                Some(3),
            ),
        }
    }

    /// The app on `screen` over the live folder `NULL0Z_LIVE`, opened with `NULL0Z_PASS` by the wallet's service
    /// once it has read the chain, its balances and addresses as the service reads them.
    fn live(screen: Screen) -> App {
        let mut app = on(screen);
        app.folder = PathBuf::from(std::env::var("NULL0Z_LIVE").expect("NULL0Z_LIVE"));
        let service = Service::start(&app.folder).expect("the service");
        let passphrase = Secret(std::env::var("NULL0Z_PASS").expect("NULL0Z_PASS"));
        service.ask("unlock", &[pass(&passphrase)]).expect("unlocked");
        let events = service.events();
        loop {
            match wallet::event(&events) {
                wallet::Event::Node(Chain::Read(_)) => break,
                wallet::Event::Ended => panic!("the service ended"),
                _ => {}
            }
        }
        let wallet::Balances { private, public, moves, mining, older } = wallet::balances(&service).expect("balances");
        (app.balances, app.moves, app.mining, app.older) = (Some((private, public)), moves, mining, older);
        let (private, public) = wallet::addresses(&service).expect("addresses");
        app.addresses = Some((private, public, None));
        app.service = Some(Arc::new(service));
        app
    }

    /// Sends what the form holds as the screen's button does, and checks the fee the review showed is the one paid,
    /// as Activity lists it.
    fn sent_live(app: &App) {
        let payment = app.payment().expect("a payment the form allows");
        let service = app.service.as_deref().expect("the service");
        // A test chain has no relays registered: `NULL0Z_DIRECT` sends to its node, as Send it directly does.
        let direct = std::env::var_os("NULL0Z_DIRECT").is_some();
        let priced = wallet::fee(service, &payment.to, payment.amount, payment.shield).expect("priced");
        let passphrase = Secret(std::env::var("NULL0Z_PASS").expect("NULL0Z_PASS"));
        let sent = (payment.to.as_str(), payment.amount, payment.memo.as_str());
        wallet::pay(service, &passphrase, sent, payment.shield, direct).expect("sent");
        let listed =
            service.ask("activity", &[("from", wallet::Value::Number(0)), ("count", wallet::Value::Number(1))]);
        let paid = listed.expect("activity").get("items").param(0).get("fee").number().expect("the fee paid");
        println!("reviewed {priced}, paid {paid}");
        assert_eq!(priced, paid);
        assert!(paid <= payment.most());
    }

    /// Send, live: 1 NLZ to `NULL0Z_TO` with a memo.
    #[test]
    #[ignore = "needs a running test-network node; NULL0Z_LIVE, NULL0Z_PASS, NULL0Z_TO"]
    fn send_live() {
        let mut app = live(Screen::Send);
        let to = std::env::var("NULL0Z_TO").expect("NULL0Z_TO");
        app.fields = vec![Secret(to), Secret("1".to_owned()), Secret("live".to_owned()), Secret::default()];
        sent_live(&app);
    }

    /// Move, live: 0.5 NLZ from the private balance to the public one, or with `NULL0Z_SHIELD` 0.25 back.
    #[test]
    #[ignore = "needs a running test-network node; NULL0Z_LIVE, NULL0Z_PASS"]
    fn move_live() {
        let mut app = live(Screen::Move);
        app.shielding = std::env::var_os("NULL0Z_SHIELD").is_some();
        let amount = if app.shielding { "0.25" } else { "0.5" };
        app.fields = vec![Secret::default(), Secret(amount.to_owned()), Secret::default(), Secret::default()];
        sent_live(&app);
    }

    /// The app as it runs, on the folder `NULL0Z_WALK` with the programs beside this test, driven by the steps a
    /// person or a script appends to `NULL0Z_WALK/../steps`, one a line: the emulator's own (`click "Continue"`,
    /// `click (300, 400)`, `type "words"`, `type enter`, `expect "Home"`), or `shot <name>`, the screen to
    /// `<name>-tiny-skia.png`, `pump <seconds>`, `wait "<text>" <seconds>` and `quit`. What each did goes to the log beside them.
    #[test]
    #[ignore = "drives the real programs: NULL0Z_WALK, with wallet, node and nlz-router beside the test"]
    fn walk() {
        use iced_test::Instruction;
        use iced_test::emulator::{Emulator, Event, Mode};
        use iced_test::futures::futures::channel::mpsc;
        use std::io::Write as _;
        use std::time::{Duration, Instant};

        let folder = PathBuf::from(std::env::var("NULL0Z_WALK").expect("NULL0Z_WALK"));
        let steps = folder.with_file_name("steps");
        let mut log = std::fs::File::create(steps.with_extension("log")).expect("the log");
        let boot = move || App::at(folder.clone());
        let program =
            iced::application(boot, App::update, App::view).theme(|_: &App| style::theme()).default_font(style::SANS);
        let (sender, mut events) = mpsc::channel(100);
        let mut emulator = Emulator::new(sender, &program, Mode::Immediate, (1040.0, 720.0).into());
        // Every action the app's tasks make is done; an instruction's own end says whether it found its target.
        let mut pump = |emulator: &mut Emulator<_>, seconds: f64| {
            let (until, mut found) = (Instant::now() + Duration::from_secs_f64(seconds), None);
            while Instant::now() < until {
                match events.try_recv() {
                    Ok(Event::Action(action)) => emulator.perform(&program, action),
                    Ok(Event::Ready) => found = found.or(Some(true)),
                    Ok(Event::Failed(_)) => found = Some(false),
                    _ => std::thread::sleep(Duration::from_millis(20)),
                }
            }
            found
        };
        let mut done = 0;
        loop {
            let all = std::fs::read_to_string(&steps).unwrap_or_default();
            let Some(step) = all.lines().nth(done).map(str::to_owned) else {
                pump(&mut emulator, 0.3);
                continue;
            };
            done += 1;
            let said = if step == "quit" {
                break;
            } else if let Some(name) = step.strip_prefix("shot ") {
                // Drawn as the screen test draws, from the emulator's view: its own screenshot spends its cache.
                let settings = iced::Settings { default_font: style::SANS, ..iced::Settings::default() };
                let mut drawn = iced_test::Simulator::with_size(settings, (1040.0, 720.0), emulator.view(&program));
                let shot =
                    drawn.snapshot(&style::theme()).and_then(|shot| shot.matches_image(steps.with_file_name(name)));
                format!("{shot:?}")
            } else if let Some(seconds) = step.strip_prefix("pump ") {
                pump(&mut emulator, seconds.parse().unwrap_or(1.0));
                "pumped".to_owned()
            } else if let Some((text, seconds)) = step.strip_prefix("wait ").and_then(|rest| rest.rsplit_once(' ')) {
                let until = Instant::now() + Duration::from_secs(seconds.parse().unwrap_or(60));
                let expect = Instruction::parse(&format!("expect {text}")).expect("a text");
                loop {
                    emulator.run(&program, expect.clone());
                    if pump(&mut emulator, 0.5) == Some(true) {
                        break "seen".to_owned();
                    }
                    if Instant::now() > until {
                        break "not seen".to_owned();
                    }
                }
            } else {
                match Instruction::parse(&step) {
                    Ok(instruction) => {
                        emulator.run(&program, instruction);
                        match pump(&mut emulator, 0.5) {
                            Some(false) => "not found".to_owned(),
                            _ => "done".to_owned(),
                        }
                    }
                    Err(e) => e.to_string(),
                }
            };
            // The step itself may hold a passphrase: only its number and what it did are written.
            let _ = writeln!(log, "{done} {said}");
        }
        drop(emulator.into_state());
    }

    /// Draws each screen, headless, to `target/screens/<screen>-<renderer>.png`, for a person to look at.
    #[test]
    fn every_screen_draws() {
        let screens = [
            (Screen::Setup, "setup"),
            (Screen::Words, "words"),
            (Screen::Check, "check"),
            (Screen::Restore, "restore"),
            (Screen::Passphrase, "passphrase"),
            (Screen::Locked, "locked"),
            (Screen::Home, "home"),
            (Screen::Home, "home-reading"),
            (Screen::Receive, "receive"),
            (Screen::Send, "send"),
            (Screen::Sending, "sending"),
            (Screen::Sent, "sent"),
            (Screen::Failed, "failed"),
            (Screen::Move, "move"),
            (Screen::Activity, "activity"),
            (Screen::Node, "run"),
            (Screen::Failed, "failed-no-relays"),
            (Screen::Network, "network"),
            (Screen::Send, "send-passphrase-wrong"),
        ];
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("screens");
        let _ = std::fs::remove_dir_all(&folder);
        for (screen, name) in screens {
            let mut app = on(screen);
            if name == "failed-no-relays" {
                app.failure =
                    Some(Refusal { code: "relays".to_owned(), message: "relays: fewer than three".to_owned() });
            }
            if name == "home-reading" {
                (app.balances, app.mining, app.chain) = (None, None, Chain::Reading(None));
            }
            if name == "send-passphrase-wrong" {
                app.failure = Some(Refusal { code: "passphrase".to_owned(), message: String::new() });
            }
            let settings = iced::Settings { default_font: style::SANS, ..iced::Settings::default() };
            let mut drawn = iced_test::Simulator::with_size(settings, (1040.0, 720.0), app.view());
            let snapshot = drawn.snapshot(&style::theme()).expect("a snapshot");
            assert!(snapshot.matches_image(folder.join(name)).expect("written"));
        }
    }
}
